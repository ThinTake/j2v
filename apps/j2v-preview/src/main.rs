#![forbid(unsafe_code)]

mod app;
mod backend;
mod icons;
mod machine;
mod scenes;
mod theme;
mod view;

#[cfg(test)]
mod ui_tests;

use std::path::PathBuf;

use j2v_live_core::PreviewQuality;
use rune::{App, AppSpec};

use crate::app::{LaunchConfig, PreviewApp, on_key, poll, setup};
use crate::scenes::SCENES;
use crate::view::view;

fn parse_launch_args(args: &[String]) -> LaunchConfig {
    let mut cfg = LaunchConfig::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if let Some(val) = arg.strip_prefix("--time=") {
            cfg.initial_time = Some(val.to_string());
        } else if arg == "--time" || arg == "-t" {
            if let Some(val) = args.get(i + 1) {
                cfg.initial_time = Some(val.clone());
                i += 1;
            }
        } else if let Some(val) = arg.strip_prefix("--quality=").or_else(|| arg.strip_prefix("--scale=")) {
            if let Some(q) = PreviewQuality::parse(val) {
                cfg.initial_quality = q;
            }
        } else if arg == "--quality" || arg == "-q" || arg == "--scale" {
            if let Some(val) = args.get(i + 1) {
                if let Some(q) = PreviewQuality::parse(val) {
                    cfg.initial_quality = q;
                }
                i += 1;
            }
        } else if arg == "--muted" {
            cfg.initial_muted = true;
        } else if !arg.starts_with('-') && cfg.project_path.is_none() {
            cfg.project_path = Some(PathBuf::from(arg));
        }
        i += 1;
    }
    cfg
}

fn init_app() -> PreviewApp {
    let launch = parse_launch_args(rune::extra_args());
    PreviewApp::from_launch(launch)
}

fn main() {
    rune::set_app_id("in.thintake.j2v-preview");
    let spec = AppSpec {
        min_size: Some((720.0, 480.0)),
        scenes: SCENES,
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("J2V Preview", (1120.0, 720.0), init_app, view)
    };
    App::new(spec).media_keys().run();
}
