//! Standalone WPT-derived CSS conformance runner (`tools/j2v-wpt`).
//!
//! Excluded from the root workspace so `html5ever` / `markup5ever_rcdom`
//! stay in this crate's own `Cargo.lock` and never touch the root one.
//!
//! ```text
//! j2v-wpt --wpt-dir tools/j2v-wpt/fixtures --out-dir .j2v/wpt-output \
//!         --check-baseline tools/j2v-wpt/baseline.json
//! ```

mod html_to_j2v;
mod report;
mod runner;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, ValueEnum};
use j2v_render::fonts::SharedFontRegistry;
use j2v_render::FontRegistry;
use walkdir::WalkDir;

use report::{build_report, check_baseline, relative_key, write_report};
use runner::{run_test, TestKind};

#[derive(Debug, Parser)]
#[command(
    name = "j2v-wpt",
    version,
    about = "WPT-derived CSS conformance runner for J2V"
)]
struct Args {
    /// Root of the WPT checkout (or a fixtures directory).
    #[arg(long)]
    wpt_dir: PathBuf,

    /// Only run tests whose path contains this substring.
    #[arg(long)]
    filter: Option<String>,

    /// Test mode filter.
    #[arg(long, value_enum, default_value_t = Mode::All)]
    mode: Mode,

    /// Directory for `wptreport.json` and failure diffs (keep under `.j2v/`).
    #[arg(long, default_value = ".j2v/wpt-output")]
    out_dir: PathBuf,

    /// Fail with exit code 1 when any baseline PASS regressed.
    #[arg(long)]
    check_baseline: Option<PathBuf>,

    /// Write the current results as the new baseline at this path.
    #[arg(long)]
    update_baseline: Option<PathBuf>,

    /// Accepted for CLI compatibility; execution is sequential (Skia
    /// surfaces and font shaping are budgeted per test, and sequential
    /// runs keep pixel comparisons deterministic).
    #[arg(long, default_value_t = 1)]
    jobs: usize,

    /// Write test/ref/diff PNGs for failing reftests under `<out-dir>/diffs/`.
    #[arg(long)]
    save_diffs: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Mode {
    All,
    Ref,
    Att,
    Cra,
}

impl Mode {
    fn wanted(&self) -> Option<TestKind> {
        match self {
            Mode::All => None,
            Mode::Ref => Some(TestKind::Reftest),
            Mode::Att => Some(TestKind::AttrLayout),
            Mode::Cra => Some(TestKind::Crash),
        }
    }
}

fn is_html(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
        .unwrap_or(false)
}

fn is_ref_file(path: &Path) -> bool {
    // Reference documents are inputs to a reftest, not standalone tests.
    // shortcut: filename convention only; upgrade to a referenced-paths
    // pre-scan when running against a full WPT checkout layout.
    path.file_name()
        .map(|n| {
            let n = n.to_string_lossy().to_ascii_lowercase();
            n.ends_with("-ref.html") || n.ends_with("-ref.htm")
        })
        .unwrap_or(false)
}

fn collect_files(wpt_dir: &Path, filter: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in WalkDir::new(wpt_dir) {
        let entry = entry.map_err(|e| format!("walk failed: {e}"))?;
        let path = entry.path();
        if !path.is_file() || !is_html(path) || is_ref_file(path) {
            continue;
        }
        if let Some(f) = filter {
            if !path.to_string_lossy().contains(f) {
                continue;
            }
        }
        files.push(path.to_path_buf());
    }
    files.sort();
    Ok(files)
}

fn run() -> Result<i32, String> {
    let args = Args::parse();
    let _ = args.jobs; // sequential execution; see the clap doc comment.

    if !args.wpt_dir.is_dir() {
        return Err(format!(
            "--wpt-dir {} is not a directory",
            args.wpt_dir.display()
        ));
    }
    let files = collect_files(&args.wpt_dir, args.filter.as_deref())?;
    let wanted = args.mode.wanted();

    let fonts = Arc::new(SharedFontRegistry::new(FontRegistry::new()));
    let mut results = Vec::new();
    for path in &files {
        let rel = relative_key(path, &args.wpt_dir);
        if let Some(result) = run_test(
            path,
            &args.wpt_dir,
            &rel,
            wanted,
            Some(&args.out_dir),
            args.save_diffs,
            &fonts,
        ) {
            println!(
                "{} {} [{}] {}",
                result.status.as_str(),
                result.path,
                result.kind,
                result.detail
            );
            results.push(result);
        }
    }

    let report = build_report(&results);
    let report_path = args.out_dir.join("wptreport.json");
    write_report(&report, &report_path)?;
    println!(
        "wrote {} (total={} pass={} fail={} skip={} pass_rate={:.4})",
        report_path.display(),
        report.summary.total,
        report.summary.pass,
        report.summary.fail,
        report.summary.skip,
        report.summary.pass_rate
    );

    if let Some(update) = &args.update_baseline {
        write_report(&report, update)?;
        println!("updated baseline {}", update.display());
    }

    if let Some(check) = &args.check_baseline {
        let diff = check_baseline(&report, check)?;
        if !diff.regressed.is_empty() {
            return Ok(1);
        }
    }
    Ok(0)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("j2v-wpt: {e}");
            ExitCode::from(2)
        }
    }
}
