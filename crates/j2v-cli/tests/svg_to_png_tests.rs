use image::ImageFormat;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#38bdf8"/></svg>"##;

fn scratch_dir() -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".j2v");
    fs::create_dir_all(&root).unwrap();
    tempfile::Builder::new()
        .prefix("svg-cli-test-")
        .tempdir_in(root)
        .unwrap()
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(args)
        .output()
        .expect("run j2v")
}

#[test]
fn svg_to_png_converts_file_and_reports_dimensions() {
    let dir = scratch_dir();
    let input = dir.path().join("diagram.svg");
    let output = dir.path().join("preview.png");
    fs::write(&input, SVG).unwrap();

    let result = run(&[
        "svg-to-png",
        input.to_str().unwrap(),
        "--width",
        "80",
        "-o",
        output.to_str().unwrap(),
        "--json",
    ]);
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let payload: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(payload["success"], true);
    assert_eq!(payload["width"], 80);
    assert_eq!(payload["height"], 40);
    assert_eq!(payload["outputPath"], output.to_string_lossy().as_ref());

    let png =
        image::load_from_memory_with_format(&fs::read(output).unwrap(), ImageFormat::Png).unwrap();
    assert_eq!(png.width(), 80);
    assert_eq!(png.height(), 40);
}

#[test]
fn svg_to_png_accepts_stdin_and_uses_default_output() {
    let dir = scratch_dir();
    let mut child = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(["svg-to-png", "-", "--json"])
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn j2v");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(SVG.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let payload: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(payload["outputPath"], ".j2v/svg-preview.png");
    assert!(dir.path().join(".j2v/svg-preview.png").is_file());
}

#[test]
fn svg_to_png_invalid_input_returns_json_error_and_nonzero() {
    let dir = scratch_dir();
    let input = dir.path().join("broken.svg");
    fs::write(&input, "<svg>").unwrap();
    let result = run(&["svg-to-png", input.to_str().unwrap(), "--json"]);
    assert!(!result.status.success());
    let payload: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(payload["success"], false);
    assert!(payload["error"]
        .as_str()
        .is_some_and(|error| error.contains("Failed to parse SVG")));
}

#[test]
fn svg_to_png_time_flag_samples_smil_frame() {
    let dir = scratch_dir();
    let input = dir.path().join("smil.svg");
    let out0 = dir.path().join("t0.png");
    let out2 = dir.path().join("t2.png");
    let anim_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
        <rect x="0" y="0" width="20" height="20" fill="#00ff00">
            <animate attributeName="x" from="0" to="20" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    fs::write(&input, anim_svg).unwrap();

    for (t, out) in [("0", &out0), ("2", &out2)] {
        let res = run(&[
            "svg-to-png",
            input.to_str().unwrap(),
            "--time",
            t,
            "-o",
            out.to_str().unwrap(),
            "--json",
        ]);
        assert!(
            res.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&res.stderr)
        );
    }

    let p0 = image::load_from_memory_with_format(&fs::read(&out0).unwrap(), ImageFormat::Png)
        .unwrap()
        .to_rgba8();
    let p2 = image::load_from_memory_with_format(&fs::read(&out2).unwrap(), ImageFormat::Png)
        .unwrap()
        .to_rgba8();
    assert_eq!(p0.get_pixel(5, 10).0, [0, 255, 0, 255]);
    assert_eq!(p0.get_pixel(30, 10).0, [0, 0, 0, 0]);
    assert_eq!(p2.get_pixel(5, 10).0, [0, 0, 0, 0]);
    assert_eq!(p2.get_pixel(30, 10).0, [0, 255, 0, 255]);
}

#[test]
fn svg_to_png_paint_only_svg_attr_parity_with_frame_baker() {
    let svg_keys = [
        "step",
        "progress",
        "reveal",
        "draw",
        "drawProgress",
        "drawIds",
        "drawId",
        "visibleIds",
        "highlightIds",
        "highlight",
        "dimOpacity",
        "smil",
        "speed",
        "timeOffset",
        "time",
        "seek",
    ];
    for key in svg_keys {
        assert!(
            j2v_render::svg::is_paint_only_svg_anim_attr(key),
            "j2v_render missing '{key}'"
        );
        assert!(
            j2v_template::is_paint_only_anim_attr(key),
            "j2v_template missing '{key}'"
        );
    }
    for non_paint in ["src", "content", "width", "height"] {
        assert!(!j2v_render::svg::is_paint_only_svg_anim_attr(non_paint));
        assert!(!j2v_template::is_paint_only_anim_attr(non_paint));
    }
}
