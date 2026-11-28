//! Sandboxed Rhai engine construction.
//!
//! The engine is locked down for untrusted template/script execution:
//! - no filesystem, network, or OS access (Rhai has none by default)
//! - `eval` disabled (prevents string-code execution escapes)
//! - strict operation / call-depth / allocation limits so a bad script
//!   terminates fast instead of freezing the CLI.

use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use rhai::Engine;

use crate::error::{TemplateError, TemplateResult};

/// Max Rhai operations per template-expansion evaluation.
pub const MAX_OPS_EXPAND: u64 = 50_000;
/// Max Rhai operations per single frame evaluation during pre-baking.
pub const MAX_OPS_FRAME: u64 = 10_000;
/// Max Rhai call depth (prevents stack overflow via recursion).
pub const MAX_CALL_LEVELS: usize = 32;
/// Max expression nesting (statements, function bodies): generous enough
/// for `for`/`if`/`fragment()` compositions, still bounded.
pub const MAX_EXPR_DEPTH: usize = 128;
pub const MAX_FN_EXPR_DEPTH: usize = 64;
/// Max allocated string size (64 KB).
pub const MAX_STRING_SIZE: usize = 64 * 1024;
/// Max array size (prevents memory exhaustion in loops).
pub const MAX_ARRAY_SIZE: usize = 4_096;
/// Max object-map size.
pub const MAX_MAP_SIZE: usize = 1_024;
/// Max source byte length accepted for any compiled Rhai script/expression.
pub const MAX_SCRIPT_BYTES: usize = 256 * 1024;
/// Max cumulative Rhai operations across a single project expansion pass.
pub const MAX_TOTAL_EXPAND_OPS: u64 = 5_000_000;
/// Max FPS accepted for frame pre-baking.
pub const MAX_BAKE_FPS: u32 = 240;
/// Max pre-baked frames per single dynamic node (100 min @ 30fps).
pub const MAX_BAKED_FRAMES_PER_NODE: usize = 180_000;
/// Max pre-baked frames across an entire project.
pub const MAX_BAKED_FRAMES_PROJECT: u64 = 1_000_000;
/// Max cumulative patch string bytes stored in pre-baked frames per project.
pub const MAX_BAKED_BYTES_PROJECT: usize = 128 * 1024 * 1024;

/// Builds the sandboxed Rhai engine shared by expansion and frame baking.
pub fn create_engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(MAX_OPS_EXPAND);
    engine.set_max_call_levels(MAX_CALL_LEVELS);
    engine.set_max_expr_depths(MAX_EXPR_DEPTH, MAX_FN_EXPR_DEPTH);
    engine.set_max_string_size(MAX_STRING_SIZE);
    engine.set_max_array_size(MAX_ARRAY_SIZE);
    engine.set_max_map_size(MAX_MAP_SIZE);
    // `eval` would allow executing freshly generated code strings;
    // template scripts must be statically analyzable, so disable it.
    engine.disable_symbol("eval");
    crate::stdlib::register_stdlib(&mut engine);
    // `fragment(name, vars)` instantiation helper (resolves via a
    // thread-local stack while a template is being expanded).
    crate::expander::register_fragment_fn(&mut engine);
    engine
}

/// Builds an expansion engine that enforces a cumulative operation budget
/// across all template evaluations in a single project load.
pub fn create_engine_with_op_budget(total_ops: Arc<AtomicU64>, max_total_ops: u64) -> Engine {
    let mut engine = create_engine();
    engine.on_progress(move |_ops| {
        let used = total_ops.fetch_add(1, Ordering::Relaxed) + 1;
        if used > max_total_ops {
            Some(rhai::Dynamic::from(format!(
                "cumulative template Rhai operation budget ({}) exceeded",
                max_total_ops
            )))
        } else {
            None
        }
    });
    engine
}

/// Builds an engine tuned for frame pre-baking (tighter op budget, since it
/// runs once per active frame per dynamic node).
pub fn create_frame_engine() -> Engine {
    let mut engine = create_engine();
    engine.set_max_operations(MAX_OPS_FRAME);
    engine
}

/// Compiles `source` and maps Rhai parse errors into [`TemplateError`].
pub fn compile_script(
    engine: &Engine,
    source: &str,
    path: &str,
    at: &str,
) -> TemplateResult<rhai::AST> {
    if source.len() > MAX_SCRIPT_BYTES {
        return Err(TemplateError::ScriptLimitExceeded {
            at: at.to_string(),
            reason: format!(
                "script size {} bytes exceeds maximum {} bytes (in '{}')",
                source.len(),
                MAX_SCRIPT_BYTES,
                path
            ),
        });
    }
    engine.compile(source).map_err(|e| {
        let msg = format_parse_error(&e);
        // Rhai `ParseError` for resource exhaustion vs syntax errors:
        // anything mentioning limits becomes ScriptLimitExceeded.
        if msg.contains("limit") || msg.contains("exceed") {
            TemplateError::ScriptLimitExceeded {
                at: at.to_string(),
                reason: format!("{} (in '{}')", msg, path),
            }
        } else {
            TemplateError::Script {
                path: path.to_string(),
                at: at.to_string(),
                reason: msg,
            }
        }
    })
}

/// Compiles a template helper script (`script` / `inlineScript`) and ensures it
/// contains only `fn` definitions (no top-level executable statements).
pub fn compile_helper_script(
    engine: &Engine,
    source: &str,
    path: &str,
    at: &str,
) -> TemplateResult<rhai::AST> {
    let ast = compile_script(engine, source, path, at)?;
    let stmts_only = ast.clone_statements_only();
    let mut cleared = stmts_only.clone();
    cleared.clear_statements();
    if format!("{:?}", stmts_only) != format!("{:?}", cleared) {
        return Err(TemplateError::Script {
            path: path.to_string(),
            at: at.to_string(),
            reason: "template helper scripts may only contain 'fn' definitions (top-level statements are not allowed)".to_string(),
        });
    }
    Ok(ast)
}

/// Human-friendly rendering of a Rhai parse error (includes line/position).
fn format_parse_error(e: &rhai::ParseError) -> String {
    format!("{}", e)
}

/// Maps a Rhai runtime `EvalAltResult` into a [`TemplateError::Expression`].
pub fn map_eval_error(e: Box<rhai::EvalAltResult>, path: &str, at: &str) -> TemplateError {
    let msg = format!("{}", e);
    // Rhai reports operation exhaustion as `ErrorRuntimeExceeded`.
    if msg.contains("operations") || msg.contains("exceed") || msg.contains("limit") {
        TemplateError::ScriptLimitExceeded {
            at: at.to_string(),
            reason: format!("{} (in '{}')", msg, path),
        }
    } else {
        TemplateError::Expression {
            path: path.to_string(),
            at: at.to_string(),
            reason: msg,
        }
    }
}
