#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod dsp;
mod i18n;
mod renderer;
mod state;
mod ui;

use crate::app::LaunchOptions;
use crate::i18n::Language;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--self-test") {
        match renderer::self_test_gpu() {
            Ok(msg) => {
                println!("{msg}");
                std::process::exit(0);
            }
            Err(err) => {
                eprintln!("Self-test failed: {err}");
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--audio-test") {
        match audio::self_test_audio() {
            Ok(msg) => {
                println!("{msg}");
                std::process::exit(0);
            }
            Err(err) => {
                eprintln!("Audio self-test failed: {err}");
                std::process::exit(1);
            }
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--render-previews") {
        let out_dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("previews"));
        match renderer::render_all_modes_validation(Some(&out_dir)) {
            Ok(summary) => {
                println!("{summary}");
                std::process::exit(0);
            }
            Err(err) => {
                eprintln!("Preview render failed: {err}");
                std::process::exit(1);
            }
        }
    }

    let mut launch = LaunchOptions::default();
    for arg in &args {
        if arg == "--setup" {
            launch.force_setup = true;
        } else if arg == "--smoke-ui" {
            launch.smoke_ui = true;
        } else if arg == "--lang=en" || arg == "--lang=english" {
            launch.lang_override = Some(Language::English);
        } else if arg == "--lang=de" || arg == "--lang=german" {
            launch.lang_override = Some(Language::German);
        }
    }

    app::run_app(launch);
}
