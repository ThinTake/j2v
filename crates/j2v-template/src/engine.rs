//! Sandboxed Rhai engine construction.
//!
//! The engine is locked down for untrusted template/script execution:
//! - no filesystem, network, or OS access (Rhai has none by default)
//! - `eval` disabled (prevents string-code execution escapes)
//! - strict operation / call-depth / allocation limits so a bad script
//!   terminates fast instead of freezing the CLI.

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
