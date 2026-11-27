#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod dsp;
mod renderer;
mod state;
mod ui;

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

    app::run_app();
}
