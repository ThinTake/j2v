//! Load-time template expansion.
//!
//! Turns custom tags (`<ui-card>`, `<leaderboard>`) into primitive node
//! trees in a single pass over the raw project JSON — before typed parsing,
//! CSS computation, and DAG timeline resolution.
//!
//! Supported authoring constructs:
//! - `{{ expr }}` — load-time Rhai expression (typed when the whole string
//!   is one expression, string-interpolated otherwise).
//! - `={{ expr }}` — frame-time reactive expression (syntax-checked here,
//!   compiled + pre-baked later by [`crate::frame_baker`]).
//! - `"children": ["{{ render_rows(props.rows) }}"]` — a `{{ }}` child that
//!   evaluates to `()` is dropped, to one node map is inserted, to an array
//!   of node maps is spliced in place.
//! - `fragment("name", #{ ... })` — instantiates a named JSON fragment with
//!   merged local variables (available inside any `{{ }}` evaluation while a
//!   template with `fragments` is being expanded).
//! - `<slot>` placeholders + caller `slot` routing (see [`crate::slots`]).
//! - `onFrame` hooks are syntax-checked here and pre-baked later.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::{atomic::AtomicU64, Arc};

use rhai::{Dynamic, Engine, ImmutableString, Map, Scope, AST};
use serde_json::Value;

use crate::engine::{compile_script, create_engine_with_op_budget, map_eval_error, MAX_SCRIPT_BYTES, MAX_TOTAL_EXPAND_OPS};
use crate::error::{best_match, TemplateError, TemplateResult};
use crate::namespace::namespace_instance;
use crate::registry::TemplateRegistry;
use crate::schema::TemplateDefinition;
use crate::slots::{SlotAssignment, splice_slots};

/// Hard cap on nested template composition (`A -> B -> A` cycles fail fast).
pub const MAX_TEMPLATE_DEPTH: usize = 16;
/// Hard cap on total expanded nodes (catches exponential blowups).
pub const MAX_EXPANDED_NODES: usize = 10_000;
/// Hard cap on JSON value visits during expansion (prevents tagless object DoS).
pub const MAX_VALUE_VISITS: usize = 250_000;

/// Escapes template/frame expression delimiters (`{{` and `={{`) in untrusted
/// text so literal user data is never compiled or evaluated as Rhai.
///
/// This is a public utility for embedders and callers sanitizing untrusted
/// external strings before splicing them into template/project JSON; it is
/// intentionally not applied automatically to authored project documents.
pub fn escape_template_braces(s: &str) -> String {
    if !s.contains("{{") {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 8);
    let mut rest = s;
    while let Some(idx) = rest.find("{{") {
        if idx > 0 && rest.as_bytes()[idx - 1] == b'=' {
            out.push_str(&rest[..idx - 1]);
            out.push_str("\\={{");
        } else {
            out.push_str(&rest[..idx]);
            out.push_str("\\{{");
        }
        rest = &rest[idx + 2..];
    }
    out.push_str(rest);
    out
}

/// Outcome of lenient expression evaluation.
enum Lenient {
    Value(Dynamic),
    /// Not parseable as Rhai: callers keep the original `{{ ... }}` text.
    Literal,
}

/// A non-fatal expansion diagnostic (unknown prop / unknown slot).
#[derive(Debug, Clone)]
pub struct TemplateWarning {
    pub code: &'static str,
    pub message: String,
    pub at: String,
    pub suggestion: Option<String>,
}

#[derive(Debug, Default)]
pub struct ExpandStats {
    pub templates_expanded: usize,
    pub nodes_generated: usize,
    pub warnings: Vec<TemplateWarning>,
}

/// Expands all template usages in the raw (bundled) project JSON in place.
pub fn expand_project_value(
    root: &mut Value,
    registry: &TemplateRegistry,
    _engine: &Engine,
    _project_vars: &HashMap<String, String>,
    project_dir: &Path,
) -> TemplateResult<ExpandStats> {
    let total_ops = Arc::new(AtomicU64::new(0));
    let scoped_engine = create_engine_with_op_budget(total_ops, MAX_TOTAL_EXPAND_OPS);
    let mut ex = Expander {
        engine: &scoped_engine,
        registry,
        project_dir: project_dir.to_path_buf(),
        depth: 0,
        stack: Vec::new(),
        instance_seq: 0,
        node_count: Rc::new(RefCell::new(0)),
        value_visits: Rc::new(RefCell::new(0)),
        ast_cache: HashMap::new(),
        stats: ExpandStats::default(),
        literal_warned: HashSet::new(),
    };
    let container_key = if root
        .get("scenes")
        .and_then(|s| s.as_array())
        .is_some()
    {
        "scenes"
    } else if root
        .get("images")
        .and_then(|i| i.as_array())
        .is_some()
    {
        "images"
    } else {
        return Err(TemplateError::InvalidDefinition {
            path: "<project>".to_string(),
            reason: "project has no 'scenes' or 'images' array".to_string(),
        });
    };
    let items = root
        .get_mut(container_key)
        .and_then(|s| s.as_array_mut())
        .ok_or_else(|| TemplateError::InvalidDefinition {
            path: "<project>".to_string(),
            reason: format!("project '{}' is not an array", container_key),
        })?;
    for (i, scene) in items.iter_mut().enumerate() {
        let at = format!("/{}/{}", container_key, i);
        if let Some(nodes) = scene.get_mut("nodes").and_then(|n| n.as_array_mut()) {
            let mut list = std::mem::take(nodes);
            // Scene/image-authored `onFrame` file refs resolve vs the project dir.
            // Template subtrees are skipped (own expansion, own directory).
            for (n, node) in list.iter_mut().enumerate() {
                resolve_onframe_files(node, project_dir, Some(registry), &format!("{}/nodes/{}", at, n))?;
            }
            let scope = Map::new();
            let nodes_at = format!("{}/nodes", at);
            ex.expand_node_list(&mut list, &scope, None, &nodes_at)?;
            for (n, node) in list.iter_mut().enumerate() {
                if node.is_object() {
                    let node_at = format!("{}/{}", nodes_at, n);
                    crate::hoist::hoist_frame_exprs_deep(node).map_err(|e| match e {
                        TemplateError::Expression { path, at: _, reason } => {
                            TemplateError::Expression { path, at: node_at, reason }
                        }
                        other => other,
                    })?;
                }
            }
            *nodes = list;
        }
    }
    if let Some(overlays) = root.get_mut("overlays").and_then(|o| o.as_array_mut()) {
        let at = "/overlays".to_string();
        let mut list = std::mem::take(overlays);
        for (n, node) in list.iter_mut().enumerate() {
            resolve_onframe_files(node, project_dir, Some(registry), &format!("{}/{}", at, n))?;
        }
        let scope = Map::new();
        ex.expand_node_list(&mut list, &scope, None, &at)?;
        for (n, node) in list.iter_mut().enumerate() {
            if node.is_object() {
                let node_at = format!("{}/{}", at, n);
                crate::hoist::hoist_frame_exprs_deep(node).map_err(|e| match e {
                    TemplateError::Expression { path, at: _, reason } => {
                        TemplateError::Expression { path, at: node_at, reason }
                    }
                    other => other,
                })?;
            }
        }
        *overlays = list;
    }
    Ok(ex.stats)
}

struct Expander<'a> {
    engine: &'a Engine,
    registry: &'a TemplateRegistry,
    project_dir: std::path::PathBuf,
    depth: usize,
    stack: Vec<String>,
    instance_seq: usize,
    node_count: Rc<RefCell<usize>>,
    value_visits: Rc<RefCell<usize>>,
    ast_cache: HashMap<String, Option<AST>>,
    stats: ExpandStats,
    /// Expressions already reported as literal fallbacks (dedupe).
    literal_warned: HashSet<String>,
}

impl<'a> Expander<'a> {
    // -- node list expansion with children splicing -------------------------

    fn expand_node_list(
        &mut self,
        list: &mut Vec<Value>,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
    ) -> TemplateResult<()> {
        let mut out: Vec<Value> = Vec::with_capacity(list.len());
        for (i, item) in list.drain(..).enumerate() {
            let item_at = format!("{}/{}", at, i);
            match item {
                // `{{ ... }}` child expression: drop / insert / splice.
                // Unparseable spans stay literal text (legacy compat).
                Value::String(s) if is_bare_expression(&s) => {
                    let expr = bare_inner(&s);
                    match self.eval_lenient(expr, scope, frag, &item_at)? {
                        Lenient::Value(dyn_val) => {
                            self.splice_dynamic(dyn_val, scope, frag, &item_at, &mut out)?;
                        }
                        Lenient::Literal => out.push(Value::String(s)),
                    }
                }
                Value::Object(_) | Value::Array(_) | Value::String(_) | Value::Number(_)
                | Value::Bool(_) | Value::Null => {
                    let mut node = item;
                    self.expand_node_value(&mut node, scope, frag, &item_at, &mut out)?;
                }
            }
        }
        *list = out;
        Ok(())
    }

    /// Expands one child-list element into `out` (1 object in, 0..N out).
    fn expand_node_value(
        &mut self,
        node: &mut Value,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
        out: &mut Vec<Value>,
    ) -> TemplateResult<()> {
        self.bump_visits(1, at)?;
        // Non-object children (numbers, plain strings) pass through untouched.
        let tag = match node.get("tag").and_then(|t| t.as_str()) {
            Some(t) => t.to_string(),
            None => {
                self.interpolate_value(node, scope, frag, at)?;
                out.push(node.clone());
                return Ok(());
            }
        };

        if tag == "slot" {
            // Explicit slot groups are consumed by the parent template call;
            // a stray top-level <slot> is kept for validation to flag.
            // Use `interpolate_node` (not `interpolate_value`) so fallback
            // `children` go through `expand_node_list` with splice/unit-drop semantics.
            self.interpolate_node(node, scope, frag, at)?;
            if let Some(children) = node.get_mut("children").and_then(|c| c.as_array_mut()) {
                let mut list = std::mem::take(children);
                self.expand_node_list(&mut list, scope, frag, &format!("{}/children", at))?;
                *children = list;
            }
            out.push(node.clone());
            return Ok(());
        }

        if self.registry.get(&tag).is_none() {
            // Primitive node: interpolate + recurse into children.
            self.bump_nodes(1, at)?;
            self.interpolate_node(node, scope, frag, at)?;
            if let Some(children) = node.get_mut("children").and_then(|c| c.as_array_mut()) {
                let mut list = std::mem::take(children);
                self.expand_node_list(&mut list, scope, frag, &format!("{}/children", at))?;
                *children = list;
            }
            // Syntax-check frame hooks on primitive nodes too.
            self.check_frame_hooks(node, at)?;
            out.push(node.clone());
            return Ok(());
        }

        // Template instance: expand to its root subtree, then recursively
        // expand the result (the subtree may nest further templates).
        // The current scope chains in as the parent scope.
        let expanded = self.expand_template_call(node, scope, at)?;
        for sub in expanded {
            let sub_tag = sub.get("tag").and_then(|t| t.as_str()).unwrap_or("");
            if self.registry.get(sub_tag).is_some() {
                let mut tmp = vec![sub];
                self.expand_node_list(&mut tmp, scope, frag, at)?;
                out.extend(tmp);
            } else {
                self.bump_nodes(1, at)?;
                out.push(sub);
            }
        }
        Ok(())
    }

    fn splice_dynamic(
        &mut self,
        dyn_val: Dynamic,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
        out: &mut Vec<Value>,
    ) -> TemplateResult<()> {
        if dyn_val.is_unit() {
            return Ok(()); // `if false { ... }` -> omitted (replaces `$if`).
        }
        let val: Value = rhai::serde::from_dynamic(&dyn_val).map_err(|e| {
            TemplateError::Expression {
                path: "<project>".to_string(),
                at: at.to_string(),
                reason: format!("template expression must return a node, node array, or () — got: {}", e),
            }
        })?;
        match val {
            Value::Array(items) => {
                // Array of node maps -> splice each through the generic path.
                let mut tmp = items;
                self.expand_node_list(&mut tmp, scope, frag, at)?;
                out.extend(tmp);
                Ok(())
            }
            Value::Object(_) => {
                let mut tmp = vec![val];
                self.expand_node_list(&mut tmp, scope, frag, at)?;
                out.extend(tmp);
                Ok(())
            }
            _ => Err(TemplateError::Expression {
                path: "<project>".to_string(),
                at: at.to_string(),
                reason: "template expression in 'children' must return a node object, an array of nodes, or ()".to_string(),
            }),
        }
    }

    // -- template call -------------------------------------------------------

    /// Expands one caller node using a registered template. Returns the
    /// expanded root node(s) (normally exactly one).
    ///
    /// `parent_scope` is the scope the caller was written in (scene scope
    /// or an outer template's scope). Caller params (`attrs`/`props`) are
    /// pre-interpolated in it; the instance scope then chains parent vars
    /// underneath the template's own props (own props win).
    fn expand_template_call(
        &mut self,
        caller: &Value,
        parent_scope: &Map,
        at: &str,
    ) -> TemplateResult<Vec<Value>> {
        let obj = caller.as_object().unwrap();
        let tag = obj.get("tag").and_then(|t| t.as_str()).unwrap().to_string();

        if self.stack.contains(&tag) {
            let mut cycle = self.stack.clone();
            cycle.push(tag.clone());
            return Err(TemplateError::RecursionLimit {
                limit: MAX_TEMPLATE_DEPTH,
                at: at.to_string(),
                cycle: cycle.join(" -> "),
            });
        }
        if self.depth >= MAX_TEMPLATE_DEPTH {
            return Err(TemplateError::RecursionLimit {
                limit: MAX_TEMPLATE_DEPTH,
                at: at.to_string(),
                cycle: format!("{} -> ... (depth {})", self.stack.join(" -> "), self.depth),
            });
        }

        let loaded = self.registry.get(&tag).ok_or_else(|| {
            let all: Vec<&str> = self.registry.templates.keys().map(|s| s.as_str()).collect();
            let suggestion = best_match(&tag, &all, 3).map(|s| {
                let src = self.registry.get(s).map(|t| t.source.clone()).unwrap_or_default();
                format!("Did you mean template '{}' (from {})?", s, src)
            });
            TemplateError::UnknownTag { tag: tag.clone(), at: at.to_string(), suggestion }
        })?;

        // ---- props: caller `props` overlaid by caller `attrs` ("slot" excluded)
        // Values may still hold `{{ }}` (resolved later against the chained
        // scope); type checks skip those and validate the resolved shape.
        let mut props_map = serde_json::Map::new();
        for key in ["props", "attrs"] {
            if let Some(o) = obj.get(key).and_then(|v| v.as_object()) {
                for (k, v) in o {
                    if k == "slot" {
                        continue;
                    }
                    let mut val = v.clone();
                    self.interpolate_value(&mut val, parent_scope, None, at)?;
                    props_map.insert(k.clone(), val);
                }
            }
        }
        validate_props(&loaded.def, &props_map, &tag, at, &mut self.stats.warnings)?;

    // Inject spec defaults for missing optional props so `{{ props.x }}`
    // always resolves (missing required props already errored above).
    for (name, spec) in &loaded.def.props {
        if !props_map.contains_key(name) {
            if let Some(default) = &spec.default {
                props_map.insert(name.clone(), default.clone());
            }
        }
    }

        // ---- instance scope: parent vars chained underneath own props
        // (own props win, including the `props` map itself).
        let mut scope = parent_scope.clone();
        let props_dyn = rhai::serde::to_dynamic(&Value::Object(props_map.clone())).map_err(|e| {
            TemplateError::Expression {
                path: loaded.def.path.clone(),
                at: at.to_string(),
                reason: format!("cannot convert template props to script values: {}", e),
            }
        })?;
        let props_rhai_map = props_dyn.try_cast::<Map>().ok_or_else(|| TemplateError::Expression {
            path: loaded.def.path.clone(),
            at: at.to_string(),
            reason: "cannot convert template props to a script map".to_string(),
        })?;
        scope.insert("props".into(), Dynamic::from_map(props_rhai_map.clone()));
        for (k, v) in props_rhai_map.iter() {
            if k != "props" && is_plain_ident(k) && !is_rhai_keyword(k) {
                scope.insert(k.clone(), v.clone());
            }
        }

        // ---- slots: partition caller children (lenient: unknown slots warn)
        let caller_children: Vec<Value> = obj
            .get("children")
            .and_then(|c| c.as_array())
            .cloned()
            .unwrap_or_default();
        let declared = loaded.def.declared_slots();
        let assignment = self.assign_slots_lenient(&caller_children, &tag, &declared, at)?;

        // ---- instance root: clone, merge caller overrides, interpolate.
        // Caller overrides keep their raw `{{ }}` and resolve against the
        // chained scope below (own props + parent vars + helpers).
        let old_root_id = loaded
            .def
            .root
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let mut root = loaded.def.root.clone();
        if let Some(script_str) = loaded.combined_script() {
            attach_template_script(&mut root, &script_str);
        }
        let instance_id = obj
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                self.instance_seq += 1;
                format!("_tpl_{}", self.instance_seq)
            });
        merge_caller_overrides(&mut root, caller, &instance_id, &props_map)?;

        self.stack.push(tag.clone());
        self.depth += 1;
        let template_dir = std::path::PathBuf::from(&loaded.def.path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.project_dir.clone());
        let result = (|| -> TemplateResult<Value> {
            // `onFrame` file refs inside the template resolve vs the
            // template directory (nested templates resolve their own).
            resolve_onframe_files(&mut root, &template_dir, Some(self.registry), at)?;
            // Interpolate the root shallowly (children get splice
            // semantics below, not string interpolation).
            let frag_ctx = FragCtx {
                fragments: loaded.def.fragments.clone(),
                script_ast: loaded.script_ast.clone(),
                base_scope: scope.clone(),
                def_path: loaded.def.path.clone(),
                project_dir: self.project_dir.clone(),
                custom_tags: self.registry.tags(),
                frag_stack: Rc::new(RefCell::new(Vec::new())),
                node_count: Rc::clone(&self.node_count),
                frag_transient_nodes: Rc::new(RefCell::new(0)),
                value_visits: Rc::clone(&self.value_visits),
                warned: Rc::new(RefCell::new(HashSet::new())),
                warnings: Rc::new(RefCell::new(Vec::new())),
            };
            let _guard = FragGuard::push(&frag_ctx, self.engine, at);
            self.interpolate_node(&mut root, &scope, Some(&frag_ctx), at)?;
            // Expand root children (splices `{{ }}` arrays, nested
            // templates, slot placeholders stay for the splice step).
            if let Some(children) = root.get_mut("children").and_then(|v| v.as_array_mut()) {
                let mut list = std::mem::take(children);
                self.expand_node_list(&mut list, &scope, Some(&frag_ctx), &format!("{}/children", at))?;
                *children = list;
            }
            drop(_guard);
            // Splice assigned slots. Caller children expand next with the
            // template scope (so `{{ }}` and `fragment()` keep working);
            // nested templates push their own fragment frame.
            let _guard2 = FragGuard::push(&frag_ctx, self.engine, at);
            let mut provided: HashMap<String, Vec<Value>> = HashMap::new();
            for (name, nodes) in &assignment.slots {
                let mut list = nodes.clone();
                // Caller-authored slot content resolves `onFrame` files vs
                // the project directory.
                for (i, item) in list.iter_mut().enumerate() {
                    resolve_onframe_files(
                        item,
                        &self.project_dir,
                        Some(self.registry),
                        &format!("{}/children/{}", at, i),
                    )?;
                }
                self.expand_node_list(&mut list, &scope, Some(&frag_ctx), &format!("{}/children", at))?;
                provided.insert(name.clone(), list);
            }
            drop(_guard2);
            // Drain literal-fallback warnings collected during fragment
            // evaluations into the expansion diagnostics.
            self.stats.warnings.extend(frag_ctx.warnings.borrow().iter().cloned());
            let assignment_expanded = SlotAssignment { slots: provided };
            // Namespace internal ids + rewrite timeline refs BEFORE splicing slots,
            // so slotted caller children keep their author-given ids and external
            // timeline references to them remain valid.
            namespace_instance(&mut root, &instance_id, old_root_id.as_deref(), &instance_id)
                .map_err(|e| match e {
                TemplateError::Namespace { at: _, reason } => TemplateError::Namespace {
                    at: at.to_string(),
                    reason,
                },
                other => other,
            })?;
            splice_slots(&mut root, &assignment_expanded);
            // Syntax-check frame hooks inside the expanded root.
            // (Node counting happens in the generic recursion so every
            // final node is counted exactly once.)
            self.check_frame_hooks_deep(&root, at)?;
            self.stats.templates_expanded += 1;
            Ok(root)
        })();
        self.depth -= 1;
        self.stack.pop();
        result.map(|r| vec![r])
    }

    fn assign_slots_lenient(
        &mut self,
        caller_children: &[Value],
        tag: &str,
        declared: &[String],
        at: &str,
    ) -> TemplateResult<SlotAssignment> {
        match SlotAssignment::from_caller_children(caller_children, tag, declared, at) {
            Ok(a) => Ok(a),
            Err(TemplateError::UnknownSlot { tag: t, slot, defines, at: a, suggestion }) => {
                self.stats.warnings.push(TemplateWarning {
                    code: "template-unknown-slot",
                    message: format!(
                        "caller passed child for slot '{}' on '<{}>', which only defines slots: [{}]",
                        slot, t, defines
                    ),
                    at: a,
                    suggestion,
                });
                Ok(SlotAssignment::lenient_route(caller_children, declared))
            }
            Err(other) => Err(other),
        }
    }

    // -- interpolation -------------------------------------------------------

    /// Recursively interpolates `{{ }}` strings in `value` (skips `={{ }}`).
    /// A string that is exactly one expression is replaced by its *typed*
    /// JSON value (numbers stay numbers); embedded expressions interpolate
    /// into the surrounding string.
    fn interpolate_value(
        &mut self,
        value: &mut Value,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
    ) -> TemplateResult<()> {
        self.bump_visits(1, at)?;
        match value {
            Value::String(s) => {
                if !s.contains("{{") {
                    return Ok(());
                }
                if let Some(expr) = as_single_expression(s).map(|e| e.to_string()) {
                    match self.eval_lenient(&expr, scope, frag, at)? {
                        Lenient::Value(dyn_val) => {
                            *value = dynamic_to_json_value(&dyn_val, at)?;
                        }
                        Lenient::Literal => {} // keep original text as-is
                    }
                } else {
                    let out = self.interpolate_string(s, scope, frag, at, false)?;
                    *s = out;
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.interpolate_value(item, scope, frag, at)?;
                }
            }
            Value::Object(map) => {
                for child in map.values_mut() {
                    self.interpolate_value(child, scope, frag, at)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Interpolates one node object: every string field except `={{ }}`
    /// frame expressions (those are syntax-checked, not evaluated).
    fn interpolate_node(
        &mut self,
        node: &mut Value,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
    ) -> TemplateResult<()> {
        match node {
            Value::Object(map) => {
                let is_raw = map.get("raw").and_then(|v| v.as_bool()).unwrap_or(false)
                    || map.get("unprocessed").and_then(|v| v.as_bool()).unwrap_or(false)
                    || map.get("attrs").and_then(|a| a.as_object()).and_then(|o| {
                        o.get("raw").and_then(|v| v.as_bool())
                            .or_else(|| o.get("unprocessed").and_then(|v| v.as_bool()))
                    }).unwrap_or(false);

                for (key, child) in map.iter_mut() {
                    // Children get splice semantics from the caller; hooks
                    // and hoisted frame sources are never interpolated.
                    if key == "children" || key == "onFrame" || key == "frameExprs" {
                        continue;
                    }
                    if is_raw && (key == "content" || key == "attrs") {
                        unescape_raw_value(child);
                        continue;
                    }
                    self.interpolate_field(child, scope, frag, at, Some(key))?;
                }
                Ok(())
            }
            _ => self.interpolate_value(node, scope, frag, at),
        }
    }

    fn interpolate_field(
        &mut self,
        value: &mut Value,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
        key: Option<&str>,
    ) -> TemplateResult<()> {
        // `key` names this value's field when known; style subtrees defer
        // `={{ }}` spans to hoisting instead of evaluating them at load time.
        self.interpolate_field_in(value, scope, frag, at, key == Some("style"))
    }

    fn interpolate_field_in(
        &mut self,
        value: &mut Value,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
        in_style: bool,
    ) -> TemplateResult<()> {
        self.bump_visits(1, at)?;
        match value {
            Value::String(s) => {
                if is_frame_expression(s) {
                    self.check_expression_syntax(frame_inner(s), at)?;
                    Ok(())
                } else if !s.contains("{{") {
                    Ok(())
                } else if let Some(expr) = as_single_expression(s).map(|e| e.to_string()) {
                    match self.eval_lenient(&expr, scope, frag, at)? {
                        Lenient::Value(dyn_val) => {
                            *value = dynamic_to_json_value(&dyn_val, at)?;
                        }
                        Lenient::Literal => {} // keep original text as-is
                    }
                    Ok(())
                } else {
                    let out = self.interpolate_string(s, scope, frag, at, in_style)?;
                    *s = out;
                    Ok(())
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.interpolate_field_in(item, scope, frag, at, in_style)?;
                }
                Ok(())
            }
            Value::Object(map) => {
                for (k, child) in map.iter_mut() {
                    self.interpolate_field_in(child, scope, frag, at, in_style || k == "style")?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Interpolates embedded `{{ }}` spans inside a larger string.
    /// (Whole-string single expressions are handled by the caller with
    /// type preservation; see `interpolate_value`.) When `in_style_string`
    /// is set, `={{ … }}` spans are preserved verbatim for the frame-expression
    /// hoisting pass instead of being evaluated at load time.
    fn interpolate_string(
        &mut self,
        s: &str,
        scope: &Map,
        frag: Option<&FragCtx>,
        at: &str,
        in_style_string: bool,
    ) -> TemplateResult<String> {
        if !s.contains("{{") {
            return Ok(s.to_string());
        }
        // Whole-string single expression here means "stringify the value"
        // (typed replacement is handled by the callers). Unparseable text
        // stays verbatim.
        if let Some(expr) = as_single_expression(s) {
            return match self.eval_lenient(expr, scope, frag, at)? {
                Lenient::Value(dyn_val) => Ok(dynamic_to_string_for_interpolation(&dyn_val)),
                Lenient::Literal => Ok(s.to_string()),
            };
        }
        // Mixed string: replace each span; unparseable spans stay literal.
        let mut out = String::with_capacity(s.len());
        for part in split_expressions(s, in_style_string) {
            match part {
                StrPart::Text(t) => out.push_str(&t),
                StrPart::Expr(expr) => match self.eval_lenient(expr, scope, frag, at)? {
                    Lenient::Value(dyn_val) => {
                        out.push_str(&dynamic_to_string_for_interpolation(&dyn_val));
                    }
                    Lenient::Literal => {
                        out.push_str("{{");
                        out.push_str(expr);
                        out.push_str("}}");
                    }
                },
            }
        }
        Ok(out)
    }

    /// Lenient evaluation: returns [`Lenient::Literal`] (plus a deduped
    /// warning) when `expr` is not parseable Rhai — legacy content such as
    /// shell `{{.Names}}` snippets renders literally. Genuinely broken
    /// expressions that *parse* (unknown variables, type errors) still fail
    /// hard so template typos never slip through silently.
    fn eval_lenient(
        &mut self,
        expr: &str,
        scope_vars: &Map,
        frag: Option<&FragCtx>,
        at: &str,
    ) -> TemplateResult<Lenient> {
        let def_path = frag
            .map(|f| f.def_path.clone())
            .unwrap_or_else(|| "<project>".to_string());
        if expr.len() > MAX_SCRIPT_BYTES {
            return Err(TemplateError::ScriptLimitExceeded {
                at: at.to_string(),
                reason: format!(
                    "expression size {} bytes exceeds maximum {} bytes (in '{}')",
                    expr.len(),
                    MAX_SCRIPT_BYTES,
                    def_path
                ),
            });
        }
        let expr_ast = if let Some(cached) = self.ast_cache.get(expr) {
            match cached {
                Some(ast) => ast.clone(),
                None => {
                    self.warn_literal_once(expr, &def_path, at, frag);
                    return Ok(Lenient::Literal);
                }
            }
        } else {
            match self.engine.compile(expr) {
                Ok(ast) => {
                    self.ast_cache.insert(expr.to_string(), Some(ast.clone()));
                    ast
                }
                Err(_) => {
                    self.ast_cache.insert(expr.to_string(), None);
                    self.warn_literal_once(expr, &def_path, at, frag);
                    return Ok(Lenient::Literal);
                }
            }
        };
        let script_ast = frag.and_then(|f| f.script_ast.clone());
        let ast = script_ast.as_ref().map(|s| s.merge(&expr_ast)).unwrap_or(expr_ast);
        let mut scope = Scope::new();
        for (k, v) in scope_vars.iter() {
            scope.push_dynamic(k.clone(), v.clone());
        }
        // Reset cumulative transient fragment node count when this outer evaluation finishes
        // so `splice_dynamic` / AST traversal can commit the final nodes without double-counting.
        struct FragTransientReset<'a>(Option<&'a Rc<RefCell<usize>>>);
        impl Drop for FragTransientReset<'_> {
            fn drop(&mut self) {
                if let Some(c) = self.0 {
                    *c.borrow_mut() = 0;
                }
            }
        }
        let _reset_guard = FragTransientReset(frag.map(|f| &f.frag_transient_nodes));

        // `fragment()` resolves via the TLS stack (FragGuard active during
        // root interpolation).
        self.engine
            .eval_ast_with_scope::<Dynamic>(&mut scope, &ast)
            .map(Lenient::Value)
            .map_err(|e| map_eval_error(e, &def_path, at))
    }

    /// Records a one-time warning for a literal-fallback expression.
    fn warn_literal_once(&mut self, expr: &str, def_path: &str, at: &str, frag: Option<&FragCtx>) {
        let key = format!("{}:{}", def_path, expr);
        let fresh = match frag {
            Some(f) => {
                let mut warned = f.warned.borrow_mut();
                warned.insert(key)
            }
            None => self.literal_warned.insert(key),
        };
        if !fresh {
            return;
        }
        let warning = TemplateWarning {
            code: "template-literal-braces",
            message: format!(
                "'{{{{ {} }}}}' is not valid Rhai and was kept as literal text",
                expr
            ),
            at: at.to_string(),
            suggestion: Some(
                "If this was meant as an expression, fix the Rhai syntax; to silence this, write '\\{{' for a literal '{{'.".to_string(),
            ),
        };
        match frag {
            Some(f) => f.warnings.borrow_mut().push(warning),
            None => self.stats.warnings.push(warning),
        }
    }

    fn check_expression_syntax(&self, expr: &str, at: &str) -> TemplateResult<()> {
        compile_script(self.engine, expr, "<expression>", at).map(|_| ())
    }

    /// Syntax-checks `={{ }}` frame expressions + `onFrame` hooks in a node.
    fn check_frame_hooks(&self, node: &Value, at: &str) -> TemplateResult<()> {
        let obj = match node.as_object() {
            Some(o) => o,
            None => return Ok(()),
        };
        let is_raw = obj.get("raw").and_then(|v| v.as_bool()).unwrap_or(false)
            || obj.get("unprocessed").and_then(|v| v.as_bool()).unwrap_or(false)
            || obj.get("attrs").and_then(|a| a.as_object()).and_then(|o| {
                o.get("raw").and_then(|v| v.as_bool())
                    .or_else(|| o.get("unprocessed").and_then(|v| v.as_bool()))
            }).unwrap_or(false);
        if is_raw {
            return Ok(());
        }
        if let Some(hook) = obj.get("onFrame").and_then(|v| v.as_str()) {
            compile_script(self.engine, hook, "<onFrame>", at).map(|_| ())?;
        }
        check_frame_exprs_in(obj, self.engine, at)
    }

    fn check_frame_hooks_deep(&self, root: &Value, at: &str) -> TemplateResult<()> {
        match root {
            Value::Object(map) => {
                self.check_frame_hooks(root, at)?;
                for child in map.values() {
                    self.check_frame_hooks_deep(child, at)?;
                }
                Ok(())
            }
            Value::Array(items) => {
                for item in items {
                    self.check_frame_hooks_deep(item, at)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn bump_nodes(&mut self, n: usize, at: &str) -> TemplateResult<()> {
        let mut count = self.node_count.borrow_mut();
        *count += n;
        if *count > MAX_EXPANDED_NODES {
            return Err(TemplateError::NodeLimit {
                nodes: *count,
                limit: MAX_EXPANDED_NODES,
                at: at.to_string(),
            });
        }
        self.stats.nodes_generated += n;
        Ok(())
    }

    fn bump_visits(&self, n: usize, at: &str) -> TemplateResult<()> {
        bump_shared_visits(&self.value_visits, n, at)
    }
}

fn bump_shared_visits(counter: &Rc<RefCell<usize>>, n: usize, at: &str) -> TemplateResult<()> {
    let mut visits = counter.borrow_mut();
    *visits += n;
    if *visits > MAX_VALUE_VISITS {
        return Err(TemplateError::ScriptLimitExceeded {
            at: at.to_string(),
            reason: format!(
                "template expansion visited {} values (limit {})",
                *visits, MAX_VALUE_VISITS
            ),
        });
    }
    Ok(())
}

fn check_frame_exprs_in(
    obj: &serde_json::Map<String, Value>,
    engine: &Engine,
    at: &str,
) -> TemplateResult<()> {
    for (key, v) in obj {
        if key == "onFrame" || key == "children" {
            continue;
        }
        match v {
            Value::String(s) if is_frame_expression(s) => {
                compile_script(engine, frame_inner(s), "<frame-expr>", at).map(|_| ())?;
            }
            Value::Object(m) => check_frame_exprs_in(m, engine, at)?,
            Value::Array(items) => {
                for item in items {
                    match item {
                        Value::String(s) if is_frame_expression(s) => {
                            compile_script(engine, frame_inner(s), "<frame-expr>", at)
                                .map(|_| ())?;
                        }
                        Value::Object(m) => check_frame_exprs_in(m, engine, at)?,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Props validation
// ---------------------------------------------------------------------------

fn validate_props(
    def: &TemplateDefinition,
    props: &serde_json::Map<String, Value>,
    tag: &str,
    at: &str,
    warnings: &mut Vec<TemplateWarning>,
) -> TemplateResult<()> {
    for (name, spec) in &def.props {
        match props.get(name) {
            None => {
                if spec.required {
                    return Err(TemplateError::MissingProp {
                        tag: tag.to_string(),
                        prop: name.clone(),
                        expected: spec.prop_type.name().to_string(),
                        at: at.to_string(),
                    });
                }
            }
            Some(v) => {
                // `{{ }}` values resolve later against the chained scope —
                // validate their shape then, not here.
                if !spec.prop_type.matches(v) && !is_unresolved_expression(v) {
                    return Err(TemplateError::PropTypeMismatch {
                        tag: tag.to_string(),
                        prop: name.clone(),
                        expected: spec.prop_type.name().to_string(),
                        got: crate::schema::PropType::json_kind(v).to_string(),
                        at: at.to_string(),
                    });
                }
            }
        }
    }
    // Unknown props -> lenient warnings (not fatal).
    let declared: Vec<&str> = def.props.keys().map(|s| s.as_str()).collect();
    for key in props.keys() {
        if !def.props.contains_key(key) {
            let suggestion = best_match(key, &declared, 3)
                .map(|s| format!("Did you mean '{}'?", s));
            warnings.push(TemplateWarning {
                code: "template-unknown-prop",
                message: format!("unknown prop '{}' passed to template '{}'", key, tag),
                at: format!("{}/attrs/{}", at, key),
                suggestion,
            });
        }
    }
    // Inject defaults for missing optional props so `{{ props.x }}` works.
    // (Done by caller scope builder — defaults live in a synthetic layer.)
    Ok(())
}

/// A value holding an unresolved `{{ }}` expression — validated after
/// chained-scope resolution instead of at prop-check time.
fn is_unresolved_expression(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains("{{"),
        Value::Array(items) => items.iter().any(is_unresolved_expression),
        Value::Object(map) => map.values().any(is_unresolved_expression),
        _ => false,
    }
}

/// Inlines a single object's `onFrame` file reference if present.
fn resolve_onframe_node(
    obj: &mut serde_json::Map<String, Value>,
    base_dir: &Path,
    at: &str,
) -> TemplateResult<()> {
    if let Some(hook) = obj.get("onFrame").and_then(|v| v.as_str()) {
        if let Some(rel) = hook.strip_prefix("file:") {
            let rel = rel.trim();
            let path = crate::registry::join_contained(base_dir, rel).ok_or_else(|| {
                TemplateError::InvalidDefinition {
                    path: base_dir.display().to_string(),
                    reason: format!(
                        "onFrame file '{}' escapes its directory at {}",
                        rel, at
                    ),
                }
            })?;
            if let Ok(meta) = std::fs::metadata(&path) {
                if meta.len() > MAX_SCRIPT_BYTES as u64 {
                    return Err(TemplateError::ScriptLimitExceeded {
                        at: at.to_string(),
                        reason: format!(
                            "onFrame file '{}' ({} bytes) exceeds maximum {} bytes",
                            path.display(),
                            meta.len(),
                            MAX_SCRIPT_BYTES
                        ),
                    });
                }
            }
            let src = std::fs::read_to_string(&path).map_err(|e| TemplateError::Io {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;
            obj.insert("onFrame".to_string(), Value::String(src));
        }
    }
    Ok(())
}

/// Inlines `onFrame` file references so frame hooks can live in standalone
/// `.rhai` files: `"onFrame": "file:scripts/pulse.rhai"` loads the file
/// (relative to `base_dir`) and uses its full content as the hook body.
/// Helpers can live in the same file (re-defined per frame, cheap) or in
/// the template's `script`/`inlineScript`.
///
/// Any `onFrame` on the node itself is inlined first (so caller-provided
/// `file:` hooks overriding template roots resolve against `base_dir`).
/// Child subtrees rooted at registered template tags are skipped when
/// `registry` is given — they resolve against their own template directory
/// during their own expansion.
/// Idempotent: already-inlined hooks are plain Rhai source.
fn resolve_onframe_files(
    value: &mut Value,
    base_dir: &Path,
    registry: Option<&TemplateRegistry>,
    at: &str,
) -> TemplateResult<()> {
    if let Some(obj) = value.as_object_mut() {
        resolve_onframe_node(obj, base_dir, at)?;
    }
    if let Some(tag) = value.get("tag").and_then(|v| v.as_str()) {
        if let Some(reg) = registry {
            if reg.get(tag).is_some() {
                return Ok(());
            }
        }
    }
    if let Some(children) = value.get_mut("children").and_then(|v| v.as_array_mut()) {
        for (i, child) in children.iter_mut().enumerate() {
            resolve_onframe_files(child, base_dir, registry, &format!("{}/children/{}", at, i))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Caller -> root override merging
// ---------------------------------------------------------------------------

/// Applies caller timing/lifecycle/style/animation overrides onto the
/// template root (caller wins over template defaults). The root id always
/// becomes the instance id (caller `id` or generated `_tpl_<n>`).
fn merge_caller_overrides(root: &mut Value, caller: &Value, instance_id: &str, props_map: &serde_json::Map<String, Value>) -> TemplateResult<()> {
    let root_obj = match root.as_object_mut() {
        Some(o) => o,
        None => return Ok(()),
    };
    let caller_obj = match caller.as_object() {
        Some(o) => o,
        None => return Ok(()),
    };
    // Timing + identity flow from the caller. The root id is always the
    // instance id (set by the caller of this function).
    root_obj.insert("id".to_string(), Value::String(instance_id.to_string()));
    for key in ["start", "duration", "end", "triggerBy"] {
        if let Some(v) = caller_obj.get(key) {
            root_obj.insert(key.to_string(), v.clone());
        }
    }
    // Style: template base, caller wins. Either side may be an object or a
    // CSS declaration string; strings merge declaration-wise (reactive
    // `={{ }}` entries go straight to frameExprs, since the typed object
    // cannot hold them) so instance overrides are never dropped.
    // String-side names normalize to camelCase to match the typed schema.
    if caller_obj.contains_key("style") {
        // Indexing is safe: presence was just checked.
        let (merged, hoists) =
            crate::hoist::merge_caller_style(root_obj.get("style"), &caller_obj["style"])?;
        match merged {
            Some(v) => {
                root_obj.insert("style".to_string(), v);
            }
            None => {
                root_obj.remove("style");
            }
        }
        if !hoists.is_empty() {
            let entry = root_obj
                .entry("frameExprs".to_string())
                .or_insert_with(|| Value::Object(Default::default()));
            if let Some(map) = entry.as_object_mut() {
                for (k, expr) in hoists {
                    map.insert(format!("style.{}", k), Value::String(expr));
                }
            }
        }
    }
    // Lifecycle animations: caller overrides when present; `animations`
    // sequences are concatenated (template first, caller appended).
    for key in ["animationIn", "animationOut"] {
        if let Some(v) = caller_obj.get(key) {
            root_obj.insert(key.to_string(), v.clone());
        }
    }
    if let Some(caller_anims) = caller_obj.get("animations").and_then(|v| v.as_array()) {
        let mut merged: Vec<Value> = root_obj
            .get("animations")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        merged.extend(caller_anims.iter().cloned());
        root_obj.insert("animations".to_string(), Value::Array(merged));
    }
    // Caller attrs + props + spec defaults merge into root attrs (caller wins,
    // `slot` excluded) so `props.*` remain available to `onFrame` / `={{ }}`
    // frame scripts at bake time.
    if !props_map.is_empty() {
        let base = root_obj
            .get("attrs")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let mut merged = base;
        for (k, v) in props_map {
            if k == "slot" {
                continue;
            }
            merged.insert(k.clone(), v.clone());
        }
        root_obj.insert("attrs".to_string(), Value::Object(merged));
    }
    // Caller frame hooks win over the template root's: a caller-provided
    // `onFrame` replaces, and `frameExprs` maps merge (caller wins).
    if let Some(hook) = caller_obj.get("onFrame") {
        root_obj.insert("onFrame".to_string(), hook.clone());
    }
    if let Some(caller_exprs) = caller_obj.get("frameExprs").and_then(|v| v.as_object()) {
        let base = root_obj
            .get("frameExprs")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let mut merged = base;
        for (k, v) in caller_exprs {
            merged.insert(k.clone(), v.clone());
        }
        root_obj.insert("frameExprs".to_string(), Value::Object(merged));
    }
    Ok(())
}

fn attach_template_script(value: &mut Value, script: &str) {
    match value {
        Value::Object(map) => {
            if !map.contains_key("script") {
                map.insert("script".to_string(), Value::String(script.to_string()));
            }
            if let Some(children) = map.get_mut("children").and_then(|c| c.as_array_mut()) {
                for child in children {
                    attach_template_script(child, script);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                attach_template_script(item, script);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Expression scanning
// ---------------------------------------------------------------------------

/// True when the whole trimmed string is exactly one `{{ expr }}`.
fn is_bare_expression(s: &str) -> bool {
    as_single_expression(s).is_some()
}

fn as_single_expression(s: &str) -> Option<&str> {
    let t = s.trim();
    if !t.starts_with("{{") || !t.ends_with("}}") {
        return None;
    }
    // Must be a single span covering the whole string.
    let spans = find_spans(t);
    if spans.len() == 1 && spans[0].0 == 0 && spans[0].1 == t.len() {
        Some(t[2..t.len() - 2].trim())
    } else {
        None
    }
}

fn is_frame_expression(s: &str) -> bool {
    s.trim_start().starts_with("={{")
}

fn frame_inner(s: &str) -> &str {
    let t = s.trim();
    let t = t.strip_prefix("={{").unwrap_or(t);
    let t = t.strip_suffix("}}").unwrap_or(t);
    t.trim()
}

fn bare_inner(s: &str) -> &str {
    as_single_expression(s).unwrap_or(s)
}

enum StrPart<'x> {
    Text(String),
    Expr(&'x str),
}

fn split_expressions(s: &str, defer_frame_spans: bool) -> Vec<StrPart<'_>> {
    let spans = find_spans(s);
    let mut parts = Vec::new();
    let mut last = 0;
    for (start, end) in spans {
        if start > last {
            parts.push(StrPart::Text(unescape_braces(&s[last..start])));
        }
        // In style declaration strings, a `{{ … }}` span immediately preceded
        // by `=` is a frame-time expression (`={{ … }}`): it belongs to the
        // hoisting pass, not to load-time interpolation. Evaluating it here
        // would either bake a load-time value into a per-frame slot or fail
        // outright on frame-scoped variables, and it would corrupt CSS
        // declaration values (`"opacity: ={{ x }};"` → `"opacity: =<value>;"`).
        // Everywhere else (content, attrs, …) `={{` keeps its legacy
        // load-time meaning, so only style strings defer.
        // `start` is a byte offset and `=` is ASCII, so `start - 1` is safe.
        let is_frame =
            defer_frame_spans && start > 0 && s.as_bytes()[start - 1] == b'=';
        if is_frame {
            parts.push(StrPart::Text(s[start..end].to_string()));
        } else {
            parts.push(StrPart::Expr(s[start + 2..end - 2].trim()));
        }
        last = end;
    }
    if last < s.len() {
        parts.push(StrPart::Text(unescape_braces(&s[last..])));
    }
    parts
}

/// `\{{` -> `{{` in literal text runs.
fn unescape_braces(t: &str) -> String {
    if t.contains("\\{{") {
        t.replace("\\{{", "{{")
    } else {
        t.to_string()
    }
}

/// Recursively unescapes `\{{` -> `{{` inside raw / unprocessed nodes
/// without evaluating any `{{ ... }}` expressions.
fn unescape_raw_value(val: &mut Value) {
    match val {
        Value::String(s) => {
            if s.contains("\\{{") {
                *s = s.replace("\\{{", "{{");
            }
        }
        Value::Array(arr) => {
            for item in arr {
                unescape_raw_value(item);
            }
        }
        Value::Object(map) => {
            for v in map.values_mut() {
                unescape_raw_value(v);
            }
        }
        _ => {}
    }
}

/// Finds `{{ ... }}` spans, aware of nested `{{ }}` and Rhai string
/// literals (`"..."`, `'...'`, backticks). Avoid literal `}}` inside
/// strings in expressions (use string concatenation instead).
///
/// Escape: a `\{{` sequence is skipped here and later unescaped to a
/// literal `{{` by [`split_expressions`], so shell snippets like
/// `docker ps --format '{{.Names}}'` survive expansion untouched.
fn find_spans(s: &str) -> Vec<(usize, usize)> {
    let bytes = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        // `\{{` escape: literal braces, not an expression.
        if bytes[i] == b'\\' && bytes[i + 1] == b'{' && i + 2 < bytes.len() && bytes[i + 2] == b'{' {
            i += 3;
            continue;
        }
        if bytes[i] == b'{' && bytes[i + 1] == b'{' {
            let start = i;
            i += 2;
            let mut depth = 1;
            let mut quote: Option<u8> = None;
            while i < bytes.len() && depth > 0 {
                let c = bytes[i];
                if let Some(q) = quote {
                    if c == b'\\' {
                        i += 2;
                        continue;
                    }
                    if c == q {
                        quote = None;
                    }
                    i += 1;
                    continue;
                }
                match c {
                    b'"' | b'\'' | b'`' => {
                        quote = Some(c);
                        i += 1;
                    }
                    b'{' if i + 1 < bytes.len() && bytes[i + 1] == b'{' => {
                        depth += 1;
                        i += 2;
                    }
                    b'}' if i + 1 < bytes.len() && bytes[i + 1] == b'}' => {
                        depth -= 1;
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            if depth == 0 {
                spans.push((start, i));
            } else {
                break; // Unterminated — eval will report it.
            }
        } else {
            i += 1;
        }
    }
    spans
}

// ---------------------------------------------------------------------------
// Dynamic <-> JSON conversions
// ---------------------------------------------------------------------------

/// Converts an evaluated Rhai value to JSON, preserving types.
/// `()` becomes `null` (so optional fields deserialize to `None`).
fn dynamic_to_json_value(d: &Dynamic, at: &str) -> TemplateResult<Value> {
    if d.is_unit() {
        return Ok(Value::Null);
    }
    rhai::serde::from_dynamic(d).map_err(|e| TemplateError::Expression {
        path: "<project>".to_string(),
        at: at.to_string(),
        reason: format!("template expression returned a non-JSON value: {}", e),
    })
}

fn dynamic_to_string_for_interpolation(d: &Dynamic) -> String {
    if d.is_unit() {
        return String::new();
    }
    if d.is_string() {
        return d.clone().try_cast::<ImmutableString>().map(|s| s.to_string()).unwrap_or_default();
    }
    if let Ok(i) = d.as_int() {
        return i.to_string();
    }
    if let Ok(f) = d.as_float() {
        return format_num(f);
    }
    if let Ok(b) = d.as_bool() {
        return b.to_string();
    }
    if d.is_array() || d.is_map() {
        if let Ok(v) = rhai::serde::from_dynamic::<Value>(d) {
            return serde_json::to_string(&v).unwrap_or_default();
        }
    }
    d.to_string()
}

fn format_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    if (v.fract()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.4}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn is_plain_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_rhai_keyword(s: &str) -> bool {
    matches!(
        s,
        "let" | "const" | "if" | "else" | "for" | "while" | "loop" | "in" | "fn"
            | "return" | "break" | "continue" | "switch" | "match" | "true" | "false"
            | "this" | "type" | "typeof" | "import" | "export" | "as" | "is" | "do"
            | "throw" | "try" | "catch" | "finally" | "private" | "public" | "static"
    )
}

// ---------------------------------------------------------------------------
// fragment() support (thread-local template context)
// ---------------------------------------------------------------------------

/// Fragment evaluation context for the template currently being expanded.
#[derive(Clone)]
struct FragCtx {
    fragments: HashMap<String, Value>,
    script_ast: Option<AST>,
    base_scope: Map,
    def_path: String,
    project_dir: std::path::PathBuf,
    /// Registered template tags: `{{ }}` inside nested custom-tag subtrees
    /// is left for the nested template's own expansion (own scope).
    custom_tags: Vec<String>,
    frag_stack: Rc<RefCell<Vec<String>>>,
    node_count: Rc<RefCell<usize>>,
    frag_transient_nodes: Rc<RefCell<usize>>,
    value_visits: Rc<RefCell<usize>>,
    /// Shared literal-fallback dedupe + warnings for this template instance.
    warned: Rc<RefCell<HashSet<String>>>,
    warnings: Rc<RefCell<Vec<TemplateWarning>>>,
}

struct FragFrame {
    engine: *const Engine,
    fragments: HashMap<String, Value>,
    script_ast: Option<AST>,
    base_scope: Map,
    def_path: String,
    project_dir: std::path::PathBuf,
    custom_tags: Vec<String>,
    frag_stack: Rc<RefCell<Vec<String>>>,
    node_count: Rc<RefCell<usize>>,
    frag_transient_nodes: Rc<RefCell<usize>>,
    value_visits: Rc<RefCell<usize>>,
    warned: Rc<RefCell<HashSet<String>>>,
    warnings: Rc<RefCell<Vec<TemplateWarning>>>,
    at: String,
}

// SAFETY: frames are pushed/popped on the same thread during the
// single-threaded load-time expansion pass; the engine outlives the guard.
unsafe impl Send for FragFrame {}

thread_local! {
    static FRAG_STACK: RefCell<Vec<FragFrame>> = RefCell::new(Vec::new());
}

struct FragGuard;

impl FragGuard {
    fn push(ctx: &FragCtx, engine: &Engine, at: &str) -> Self {
        FRAG_STACK.with(|s| {
            s.borrow_mut().push(FragFrame {
                engine: engine as *const Engine,
                fragments: ctx.fragments.clone(),
                script_ast: ctx.script_ast.clone(),
                base_scope: ctx.base_scope.clone(),
                def_path: ctx.def_path.clone(),
                project_dir: ctx.project_dir.clone(),
                custom_tags: ctx.custom_tags.clone(),
                frag_stack: Rc::clone(&ctx.frag_stack),
                node_count: Rc::clone(&ctx.node_count),
                frag_transient_nodes: Rc::clone(&ctx.frag_transient_nodes),
                value_visits: Rc::clone(&ctx.value_visits),
                warned: Rc::clone(&ctx.warned),
                warnings: Rc::clone(&ctx.warnings),
                at: at.to_string(),
            })
        });
        FragGuard
    }
}

impl Drop for FragGuard {
    fn drop(&mut self) {
        FRAG_STACK.with(|s| {
            s.borrow_mut().pop();
        });
    }
}

struct FragNameGuard(Rc<RefCell<Vec<String>>>);

impl Drop for FragNameGuard {
    fn drop(&mut self) {
        self.0.borrow_mut().pop();
    }
}

/// Native `fragment(name, vars)` callable from any `{{ }}` expression while
/// a template with `fragments` is being expanded.
fn fragment_native(
    name: ImmutableString,
    vars: Map,
) -> Result<Dynamic, Box<rhai::EvalAltResult>> {
    let err = |msg: String| -> Box<rhai::EvalAltResult> {
        Box::new(rhai::EvalAltResult::ErrorRuntime(
            msg.into(),
            rhai::Position::NONE,
        ))
    };
    let (
        engine_ptr,
        mut node,
        mut scope,
        def_path,
        project_dir,
        at,
        frag_stack,
        node_count,
        frag_transient_nodes,
        value_visits,
    ) = FRAG_STACK.with(|s| {
        let stack = s.borrow();
        let frame = stack
            .last()
            .ok_or_else(|| err("fragment() is only available inside template expansion".to_string()))?;
        let frag = frame.fragments.get(name.as_str()).ok_or_else(|| {
            err(format!("unknown fragment '{}' (in {})", name, frame.def_path))
        })?;
        Ok::<_, Box<rhai::EvalAltResult>>((
            frame.engine,
            frag.clone(),
            frame.base_scope.clone(),
            frame.def_path.clone(),
            frame.project_dir.clone(),
            frame.at.clone(),
            Rc::clone(&frame.frag_stack),
            Rc::clone(&frame.node_count),
            Rc::clone(&frame.frag_transient_nodes),
            Rc::clone(&frame.value_visits),
        ))
    })?;

    let name_str = name.to_string();
    {
        let mut stack = frag_stack.borrow_mut();
        if stack.contains(&name_str) || stack.len() >= MAX_TEMPLATE_DEPTH {
            let mut cycle = stack.clone();
            cycle.push(name_str);
            return Err(err(format!(
                "fragment recursion limit exceeded ({} levels): {}",
                MAX_TEMPLATE_DEPTH,
                cycle.join(" -> ")
            )));
        }
        stack.push(name_str);
    }
    let _name_guard = FragNameGuard(frag_stack);

    // Merge call vars over the template scope.
    for (k, v) in vars.iter() {
        scope.insert(k.clone(), v.clone());
    }
    // Interpolate the fragment with the merged scope (nested
    // fragment() calls re-enter through the same TLS stack).
    let engine: &Engine = unsafe { &*engine_ptr };
    let mut sub = ExpanderLite {
        engine,
        project_dir: &project_dir,
        node_count: &node_count,
        frag_transient_nodes: &frag_transient_nodes,
        value_visits: &value_visits,
    };
    sub.interpolate(&mut node, &scope, &def_path, &at)
        .map_err(|e| err(e.to_string()))?;
    rhai::serde::to_dynamic(&node)
        .map_err(|e| err(format!("fragment '{}' produced non-JSON values: {}", name, e)))
}

/// True when `value` is a node object whose tag is a registered template
/// (resolved via the TLS fragment stack's tag snapshot).
fn is_custom_tag(value: &Value) -> bool {
    let tag = match value.get("tag").and_then(|t| t.as_str()) {
        Some(t) => t,
        None => return false,
    };
    FRAG_STACK.with(|s| {
        s.borrow()
            .last()
            .map(|f| f.custom_tags.iter().any(|t| t == tag))
            .unwrap_or(false)
    })
}
/// - `children` arrays get splice semantics (bare `{{ }}` -> drop/insert).
/// - Nested custom-tag subtrees are left untouched for the outer recursion
///   (they expand with the nested template's own scope).
struct ExpanderLite<'a> {
    engine: &'a Engine,
    project_dir: &'a Path,
    node_count: &'a Rc<RefCell<usize>>,
    frag_transient_nodes: &'a Rc<RefCell<usize>>,
    value_visits: &'a Rc<RefCell<usize>>,
}

impl<'a> ExpanderLite<'a> {
    fn interpolate(&mut self, value: &mut Value, scope: &Map, def_path: &str, at: &str) -> TemplateResult<()> {
        self.interpolate_in(value, scope, def_path, at, false)
    }

    /// `in_style_string` defers `={{ … }}` spans to the hoisting pass
    /// instead of evaluating them at load time (see `interpolate_string`).
    fn interpolate_in(
        &mut self,
        value: &mut Value,
        scope: &Map,
        def_path: &str,
        at: &str,
        in_style_string: bool,
    ) -> TemplateResult<()> {
        bump_shared_visits(self.value_visits, 1, at)?;
        if is_custom_tag(value) {
            return Ok(());
        }
        match value {
            Value::String(s) => {
                if is_frame_expression(s) {
                    return Ok(());
                }
                if !s.contains("{{") {
                    return Ok(());
                }
                if let Some(expr) = as_single_expression(s).map(|e| e.to_string()) {
                    match self.eval(&expr, scope, def_path, at)? {
                        Lenient::Value(d) => {
                            *value = dynamic_to_json_value(&d, at)?;
                        }
                        Lenient::Literal => {} // keep original text as-is
                    }
                } else {
                    let mut out = String::with_capacity(s.len());
                    for part in split_expressions(s, in_style_string) {
                        match part {
                            StrPart::Text(t) => out.push_str(&t),
                            StrPart::Expr(expr) => match self.eval(expr, scope, def_path, at)? {
                                Lenient::Value(d) => {
                                    out.push_str(&dynamic_to_string_for_interpolation(&d));
                                }
                                Lenient::Literal => {
                                    out.push_str("{{");
                                    out.push_str(expr);
                                    out.push_str("}}");
                                }
                            },
                        }
                    }
                    *s = out;
                }
                Ok(())
            }
            Value::Array(items) => {
                for item in items {
                    self.interpolate_in(item, scope, def_path, at, in_style_string)?;
                }
                Ok(())
            }
            Value::Object(map) => {
                if map.contains_key("tag") {
                    let transient = {
                        let mut c = self.frag_transient_nodes.borrow_mut();
                        *c += 1;
                        *c
                    };
                    let total = *self.node_count.borrow() + transient;
                    if total > MAX_EXPANDED_NODES {
                        return Err(TemplateError::NodeLimit {
                            nodes: total,
                            limit: MAX_EXPANDED_NODES,
                            at: at.to_string(),
                        });
                    }
                }
                // `onFrame` file refs inside fragments resolve vs the
                // template directory (or `project_dir` for `<builtin>:` templates).
                let base = if def_path.starts_with('<') {
                    self.project_dir.to_path_buf()
                } else {
                    std::path::PathBuf::from(def_path)
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(|p| p.to_path_buf())
                        .unwrap_or_else(|| self.project_dir.to_path_buf())
                };
                resolve_onframe_node(map, &base, at)?;
                // Children first with splice semantics, then other fields.
                if let Some(children) = map.get_mut("children").and_then(|v| v.as_array_mut()) {
                    let mut spliced: Vec<Value> = Vec::with_capacity(children.len());
                    for mut item in std::mem::take(children) {
                        if let Value::String(s) = &item {
                            if is_bare_expression(s) {
                                let expr = bare_inner(s);
                                match self.eval(expr, scope, def_path, at)? {
                                    Lenient::Value(d) => {
                                        if d.is_unit() {
                                            continue;
                                        }
                                        let val: Value = rhai::serde::from_dynamic(&d).map_err(|e| {
                                            TemplateError::Expression {
                                                path: def_path.to_string(),
                                                at: at.to_string(),
                                                reason: format!("fragment expression must return a node, node array, or (): {}", e),
                                            }
                                        })?;
                                        match val {
                                            Value::Array(nodes) => {
                                                for mut n in nodes {
                                                    self.interpolate_in(&mut n, scope, def_path, at, false)?;
                                                    spliced.push(n);
                                                }
                                            }
                                            Value::Object(_) => {
                                                let mut node_val = val;
                                                self.interpolate_in(&mut node_val, scope, def_path, at, false)?;
                                                spliced.push(node_val);
                                            }
                                            _ => {
                                                return Err(TemplateError::Expression {
                                                    path: def_path.to_string(),
                                                    at: at.to_string(),
                                                    reason: "fragment expression in 'children' must return a node object, an array of nodes, or ()".to_string(),
                                                });
                                            }
                                        }
                                        continue;
                                    }
                                    Lenient::Literal => {} // keep literal text as-is
                                }
                            }
                        }
                        self.interpolate_in(&mut item, scope, def_path, at, false)?;
                        spliced.push(item);
                    }
                    *children = spliced;
                }
                for (key, child) in map.iter_mut() {
                    if key == "children" {
                        continue;
                    }
                    self.interpolate_in(child, scope, def_path, at, in_style_string || key == "style")?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn eval(&self, expr: &str, scope_vars: &Map, def_path: &str, at: &str) -> Result<Lenient, TemplateError> {
        // Peek the current frame for helper AST (innermost template wins).
        let frame = FRAG_STACK.with(|s| {
            s.borrow().last().map(|f| {
                (
                    f.script_ast.clone(),
                    Rc::clone(&f.warned),
                    Rc::clone(&f.warnings),
                    f.def_path.clone(),
                )
            })
        });
        let (script_ast, warned, warnings, frame_path) = frame.unwrap_or_else(|| {
            (
                None,
                Rc::new(RefCell::new(HashSet::new())),
                Rc::new(RefCell::new(Vec::new())),
                def_path.to_string(),
            )
        });
        let expr_ast = match self.engine.compile(expr) {
            Ok(ast) => ast,
            Err(_) => {
                let key = format!("{}:{}", frame_path, expr);
                if warned.borrow_mut().insert(key) {
                    warnings.borrow_mut().push(TemplateWarning {
                        code: "template-literal-braces",
                        message: format!(
                            "'{{{{ {} }}}}' is not valid Rhai and was kept as literal text",
                            expr
                        ),
                        at: at.to_string(),
                        suggestion: Some(
                            "If this was meant as an expression, fix the Rhai syntax; to silence this, write '\\{{' for a literal '{{'.".to_string(),
                        ),
                    });
                }
                return Ok(Lenient::Literal);
            }
        };
        let ast = script_ast.as_ref().map(|s| s.merge(&expr_ast)).unwrap_or(expr_ast);
        let mut scope = Scope::new();
        for (k, v) in scope_vars.iter() {
            scope.push_dynamic(k.clone(), v.clone());
        }
        self.engine
            .eval_ast_with_scope::<Dynamic>(&mut scope, &ast)
            .map(Lenient::Value)
            .map_err(|e| map_eval_error(e, def_path, at))
    }
}

/// Registers the `fragment()` helper on the shared engine.
pub fn register_fragment_fn(engine: &mut Engine) {
    engine.register_fn("fragment", fragment_native);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_text(parts: &[StrPart<'_>]) -> Vec<String> {
        parts
            .iter()
            .map(|p| match p {
                StrPart::Text(t) => format!("T:{}", t),
                StrPart::Expr(e) => format!("E:{}", e),
            })
            .collect()
    }

    #[test]
    fn frame_spans_survive_interpolation_verbatim_in_style_strings() {
        // `={{ }}` (note the `=`) marks a frame-time expression. Inside a
        // CSS declaration string it must not be evaluated at load time, even
        // embedded in a larger string.
        let parts = split_expressions("width: 200px; opacity: ={{ 0.5 }};", true);
        // The `=` stays with the preceding text and the `{{ … }}` span is
        // preserved verbatim (not evaluated); together they reassemble to
        // the original string for the hoisting pass.
        assert_eq!(
            is_text(&parts),
            vec![
                "T:width: 200px; opacity: =".to_string(),
                "T:{{ 0.5 }}".to_string(),
                "T:;".to_string(),
            ]
        );
    }

    #[test]
    fn frame_spans_still_interpolate_outside_style_strings() {
        // Content/attrs keep legacy load-time interpolation: `v={{ x }}`
        // evaluates at load time.
        let parts = split_expressions("v={{ x }}", false);
        assert_eq!(
            is_text(&parts),
            vec!["T:v=".to_string(), "E:x".to_string()]
        );
    }

    #[test]
    fn plain_spans_still_interpolate() {
        let parts = split_expressions("hello {{ name }}, you are {{ age }}", false);
        assert_eq!(
            is_text(&parts),
            vec![
                "T:hello ".to_string(),
                "E:name".to_string(),
                "T:, you are ".to_string(),
                "E:age".to_string(),
            ]
        );
    }

    #[test]
    fn equals_without_braces_is_just_text() {
        let parts = split_expressions("a=b", true);
        assert_eq!(is_text(&parts), vec!["T:a=b".to_string()]);
    }
}
