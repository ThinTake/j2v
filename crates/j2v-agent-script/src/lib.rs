//! Workspace-jailed, resource-bounded Rhai execution runtime for user-facing
//! J2V agents.
//!
//! Unlike `j2v-template` (which executes untrusted project templates with zero
//! I/O), this runtime provides workspace-contained filesystem helpers (`fs_*`),
//! JSON/regex/XML/math/word-anchor utilities, strict operation and wall-clock
//! deadlines, disk quota enforcement, and executable extension hygiene.

pub mod error;
pub mod fs;
pub mod helpers;

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rhai::{Dynamic, Engine, EvalAltResult, Map, Scope};
use serde::Serialize;

pub use error::AgentScriptError;
pub use fs::{FsPolicy, WorkspaceFs};
use helpers::HelperBudget;

const DEFAULT_MAX_OPERATIONS: u64 = 10_000_000;
const DEFAULT_MAX_SCRIPT_BYTES: usize = 1024 * 1024;
const DEFAULT_TIMEOUT_MS: u64 = 10_000;
const DEFAULT_MAX_LOGS: usize = 1_000;
const DEFAULT_MAX_LOG_BYTES: usize = 512 * 1024;

/// Resource limits and filesystem guardrails for [`run_rhai`].
#[derive(Debug, Clone)]
pub struct RunRhaiConfig {
    pub max_operations: u64,
    pub max_script_bytes: usize,
    pub timeout: Duration,
    pub fs_policy: FsPolicy,
    pub max_logs: usize,
    pub max_log_bytes: usize,
}

impl Default for RunRhaiConfig {
    fn default() -> Self {
        Self {
            max_operations: DEFAULT_MAX_OPERATIONS,
            max_script_bytes: DEFAULT_MAX_SCRIPT_BYTES,
            timeout: Duration::from_millis(DEFAULT_TIMEOUT_MS),
            fs_policy: FsPolicy::default(),
            max_logs: DEFAULT_MAX_LOGS,
            max_log_bytes: DEFAULT_MAX_LOG_BYTES,
        }
    }
}

/// Execution telemetry returned alongside a [`run_rhai`] script result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRhaiStats {
    pub ops_used: u64,
    pub duration_ms: u64,
    pub files_written: usize,
    pub bytes_written: u64,
}

/// Successful output from [`run_rhai`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRhaiOutput {
    pub success: bool,
    pub result: serde_json::Value,
    pub logs: Vec<String>,
    pub stats: RunRhaiStats,
}

/// Evaluates `script` inside a Rhai sandbox jailed to `workspace_root`.
pub fn run_rhai(
    workspace_root: &Path,
    script: &str,
    args: Option<&serde_json::Value>,
    config: &RunRhaiConfig,
) -> Result<RunRhaiOutput, AgentScriptError> {
    if script.len() > config.max_script_bytes {
        return Err(AgentScriptError::Compile(format!(
            "script size {} bytes exceeds maximum {} bytes",
            script.len(),
            config.max_script_bytes
        )));
    }

    let start = Instant::now();
    let timeout_ms = config.timeout.as_millis() as u64;
    let deadline = start + config.timeout;

    let wfs = WorkspaceFs::new_with_deadline(
        workspace_root,
        config.fs_policy.clone(),
        Some((deadline, timeout_ms)),
    )?;

    let mut engine = Engine::new();
    engine.set_max_operations(config.max_operations);
    engine.set_max_call_levels(64);
    engine.set_max_expr_depths(128, 64);
    engine.set_max_string_size(config.fs_policy.max_file_bytes);
    engine.set_max_array_size(50_000);
    engine.set_max_map_size(50_000);
    engine.disable_symbol("eval");

    let budget = HelperBudget {
        deadline,
        timeout_ms,
        max_string_bytes: config.fs_policy.max_file_bytes,
    };
    j2v_template::stdlib::register_stdlib(&mut engine);
    helpers::register_helpers(&mut engine, budget);
    fs::register_workspace_fs(&mut engine, wfs.clone());

    let log_buf: Arc<Mutex<(Vec<String>, usize)>> = Arc::new(Mutex::new((Vec::new(), 0)));
    let max_logs = config.max_logs;
    let max_log_bytes = config.max_log_bytes;

    let l_print = Arc::clone(&log_buf);
    engine.on_print(move |s| append_log(&l_print, s, max_logs, max_log_bytes));

    let l_debug = Arc::clone(&log_buf);
    engine.on_debug(move |s, src, pos| {
        let line = match src {
            Some(src) => format!("[debug {}:{}] {}", src, pos, s),
            None => format!("[debug {}] {}", pos, s),
        };
        append_log(&l_debug, &line, max_logs, max_log_bytes);
    });

    let ops_used = Arc::new(AtomicU64::new(0));
    let timed_out = Arc::new(AtomicBool::new(false));
    let ops_ref = Arc::clone(&ops_used);
    let to_ref = Arc::clone(&timed_out);
    engine.on_progress(move |count| {
        ops_ref.store(count, Ordering::Relaxed);
        if Instant::now() > deadline {
            to_ref.store(true, Ordering::Relaxed);
            Some(Dynamic::UNIT)
        } else {
            None
        }
    });

    let ast = engine
        .compile(script)
        .map_err(|e| AgentScriptError::Compile(e.to_string()))?;

    let mut scope = Scope::new();
    let args_dyn = match args {
        Some(v) => rhai::serde::to_dynamic(v)
            .map_err(|e| AgentScriptError::Json(e.to_string()))?,
        None => Dynamic::from(Map::new()),
    };
    scope.push_dynamic("args", args_dyn);

    let raw_res = engine.eval_ast_with_scope::<Dynamic>(&mut scope, &ast);
    if timed_out.load(Ordering::Relaxed) {
        return Err(AgentScriptError::Timeout(timeout_ms));
    }

    let dyn_val = raw_res.map_err(|e| match *e {
        EvalAltResult::ErrorTerminated(_, _) => AgentScriptError::Timeout(timeout_ms),
        other => AgentScriptError::Runtime(other.to_string()),
    })?;

    let result = if dyn_val.is_unit() {
        serde_json::Value::Null
    } else {
        rhai::serde::from_dynamic::<serde_json::Value>(&dyn_val)
            .map_err(|e| AgentScriptError::Json(e.to_string()))?
    };

    let (files_written, bytes_written) = wfs.stats();
    let collected_logs = log_buf
        .lock()
        .map(|g| g.0.clone())
        .unwrap_or_default();

    Ok(RunRhaiOutput {
        success: true,
        result,
        logs: collected_logs,
        stats: RunRhaiStats {
            ops_used: ops_used.load(Ordering::Relaxed),
            duration_ms: start.elapsed().as_millis() as u64,
            files_written,
            bytes_written,
        },
    })
}

fn append_log(
    log_buf: &Arc<Mutex<(Vec<String>, usize)>>,
    line: &str,
    max_logs: usize,
    max_log_bytes: usize,
) {
    if let Ok(mut guard) = log_buf.lock() {
        if guard.0.len() >= max_logs {
            return;
        }
        let Some(next_bytes) = guard.1.checked_add(line.len()) else {
            return;
        };
        if next_bytes > max_log_bytes {
            return;
        }
        guard.1 = next_bytes;
        guard.0.push(line.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs as stdfs;

    #[test]
    fn workspace_fs_blocks_escapes_git_and_executables() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = RunRhaiConfig::default();

        for bad_script in [
            r#"fs_write("../escape.txt", "x");"#,
            r#"fs_write("sub/../../escape.txt", "x");"#,
            r#"fs_write("/etc/passwd", "x");"#,
            r#"fs_write("C:\\temp\\bad.txt", "x");"#,
            r#"fs_write(".git/config", "x");"#,
            r#"fs_write("nested/.git/config", "x");"#,
            r#"fs_write("nested/.GIT/hooks/pre-commit", "x");"#,
            r#"fs_write("run.py", "print(1)");"#,
            r#"fs_write("evil.ps1", "dir");"#,
            r#"fs_write("mod.mjs", "export {}");"#,
            r#"fs_write("bin.exe", "MZ");"#,
            r#"fs_write("mod.dll", "MZ");"#,
            r#"fs_write(".j2v/.trash/item.txt", "x");"#,
            r#"fs_write(".J2V/.TRASH/item.txt", "x");"#,
        ] {
            let res = run_rhai(dir.path(), bad_script, None, &cfg);
            assert!(res.is_err(), "expected failure for script: {bad_script}");
        }

        // Write valid JSON/Markdown/SVG files inside workspace and glob/copy/soft-delete.
        let ok_script = r#"
            fs_write("content/part1.json", to_json(#{ "title": args.title, "n": 42 }));
            let data = parse_json(fs_read("content/part1.json"));
            fs_mkdir("out");
            fs_copy("content/part1.json", "out/copy.json");
            let found = fs_glob("**/*.json");
            let rm_ok_before = fs_exists("out/copy.json");
            fs_remove("out/copy.json");
            let rm_ok_after = fs_exists("out/copy.json");
            #{
                title: data.title,
                n: data.n,
                found: found,
                rm_before: rm_ok_before,
                rm_after: rm_ok_after,
            }
        "#;
        let args = serde_json::json!({ "title": "Fractions" });
        let out = run_rhai(dir.path(), ok_script, Some(&args), &cfg).unwrap();
        assert!(out.success);
        assert_eq!(out.result["title"], "Fractions");
        assert_eq!(out.result["n"], 42);
        assert_eq!(out.result["rm_before"], true);
        assert_eq!(out.result["rm_after"], false);
        assert!(out.stats.files_written >= 2);
        let trash_dir = dir.path().join(".j2v").join(".trash");
        assert!(trash_dir.is_dir());
        assert_eq!(stdfs::read_dir(&trash_dir).unwrap().count(), 1);
    }

    #[test]
    fn quota_mkdir_and_file_size_caps_are_enforced() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunRhaiConfig::default();
        cfg.fs_policy.max_file_bytes = 32;
        cfg.fs_policy.max_workspace_bytes = 48;
        cfg.fs_policy.max_workspace_files = 2;

        // Pre-existing oversized file on disk is rejected by fs_read.
        stdfs::write(dir.path().join("huge.txt"), vec![b'a'; 40]).unwrap();
        let err_read = run_rhai(dir.path(), r#"fs_read("huge.txt");"#, None, &cfg).unwrap_err();
        assert!(err_read.to_string().contains("exceeds maximum"), "got: {err_read}");
        stdfs::remove_file(dir.path().join("huge.txt")).unwrap();

        // Direct write_text enforces max_file_bytes.
        let wfs = WorkspaceFs::new(dir.path(), cfg.fs_policy.clone()).unwrap();
        let err_big = wfs.write_text("big.txt", &"x".repeat(33)).unwrap_err();
        assert!(matches!(err_big, AgentScriptError::FileTooLarge { .. }), "got: {err_big}");

        // mkdir counts against workspace entry quota (3 dirs > max 2).
        let err_mkdir = run_rhai(dir.path(), r#"fs_mkdir("a/b/c");"#, None, &cfg).unwrap_err();
        assert!(err_mkdir.to_string().contains("quota exceeded"), "got: {err_mkdir}");

        let err_quota = run_rhai(
            dir.path(),
            r#"
                fs_write("a.txt", "12345678901234567890123456");
                fs_write("b.txt", "12345678901234567890123456");
            "#,
            None,
            &cfg,
        )
        .unwrap_err();
        assert!(err_quota.to_string().contains("quota exceeded"), "got: {err_quota}");
    }

    #[test]
    fn limits_ops_timeout_script_size_and_eval_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunRhaiConfig::default();
        cfg.max_operations = 5_000;
        let err_ops = run_rhai(
            dir.path(),
            "let x = 0; loop { x += 1; }",
            None,
            &cfg,
        )
        .unwrap_err();
        assert!(matches!(err_ops, AgentScriptError::Runtime(_)));

        let mut cfg_small_script = RunRhaiConfig::default();
        cfg_small_script.max_script_bytes = 16;
        let err_script = run_rhai(dir.path(), "let x = 1 + 2 + 3 + 4;", None, &cfg_small_script)
            .unwrap_err();
        assert!(err_script.to_string().contains("exceeds maximum"));

        let mut cfg_to = RunRhaiConfig::default();
        cfg_to.max_operations = 50_000_000;
        cfg_to.timeout = Duration::from_millis(20);
        let err_to = run_rhai(
            dir.path(),
            "let x = 0; loop { x += 1; }",
            None,
            &cfg_to,
        )
        .unwrap_err();
        assert!(matches!(err_to, AgentScriptError::Timeout(_)));

        let err_eval = run_rhai(dir.path(), r#"eval("1 + 1")"#, None, &RunRhaiConfig::default())
            .unwrap_err();
        assert!(matches!(
            err_eval,
            AgentScriptError::Compile(_) | AgentScriptError::Runtime(_)
        ));
    }

    #[test]
    fn helpers_cover_edge_cases_logs_and_amplification() {
        let dir = tempfile::tempdir().unwrap();
        let script = r#"
            let g = gcd(48, 18);
            let g_min = gcd(-9223372036854775807 - 1, 0);
            let esc = xml_escape("<a & 'b'>\"");
            let nums = regex_find_all("\\d+", "a12 b345");
            let parts = regex_split(",\\s*", "x, y, z");
            let rep = regex_replace_all("(\\d+)", "p1 q2", "[$1]");
            let tokens = j2v_word_tokens("The quick cat jumps over the cat!");
            let anchors = j2v_word_anchors("The quick cat jumps over the cat!", "vo", [0.0, 0.5, 1.0]);
            print("computed ok");
            #{
                g: g,
                g_min: g_min,
                esc: esc,
                nums: nums,
                parts: parts,
                rep: rep,
                token_count: tokens.len(),
                second_cat: tokens[6].anchorToken,
                anchors: anchors,
                eased: lerp(0, 100, 0.25),
            }
        "#;
        let out = run_rhai(dir.path(), script, None, &RunRhaiConfig::default()).unwrap();
        assert_eq!(out.result["g"], 6);
        assert!(out.result["g_min"].as_i64().unwrap() > 0);
        assert_eq!(out.result["esc"], "&lt;a &amp; &apos;b&apos;&gt;&quot;");
        assert_eq!(out.result["nums"], serde_json::json!(["12", "345"]));
        assert_eq!(out.result["parts"], serde_json::json!(["x", "y", "z"]));
        assert_eq!(out.result["rep"], "p[1] q[2]");
        assert_eq!(out.result["token_count"], 7);
        assert_eq!(out.result["second_cat"], "cat#2");
        assert_eq!(out.result["eased"], 25.0);
        assert_eq!(out.logs, vec!["computed ok".to_string()]);
        let anchors = out.result["anchors"].as_array().unwrap();
        assert_eq!(anchors.len(), 3);
        assert!(anchors[0].as_str().unwrap().starts_with("vo@word:"));

        // NaN target rejected cleanly (does not map silently to token 0).
        let nan_err = run_rhai(
            dir.path(),
            r#"j2v_word_anchors("one two", "vo", [0.0 / 0.0]);"#,
            None,
            &RunRhaiConfig::default(),
        )
        .unwrap_err();
        assert!(nan_err.to_string().contains("finite numbers"), "got: {nan_err}");

        // regex_replace_all respects max_string_size output amplification cap.
        let mut amp_cfg = RunRhaiConfig::default();
        amp_cfg.fs_policy.max_file_bytes = 64;
        let amp_err = run_rhai(
            dir.path(),
            r#"regex_replace_all("a", "aaaaaaaa", "1234567890");"#,
            None,
            &amp_cfg,
        )
        .unwrap_err();
        assert!(amp_err.to_string().contains("exceeded maximum"), "got: {amp_err}");

        // One oversized print does not poison log_bytes for subsequent smaller logs.
        let mut log_cfg = RunRhaiConfig::default();
        log_cfg.max_log_bytes = 16;
        let log_out = run_rhai(
            dir.path(),
            r#"
                print("this string is longer than sixteen bytes");
                print("ok");
            "#,
            None,
            &log_cfg,
        )
        .unwrap();
        assert_eq!(log_out.logs, vec!["ok".to_string()]);
    }
}
