mod ai;
mod audio;
mod autodetect;
mod benchmark;
mod brand;
mod calendar;
mod call_names;
mod config;
mod design;
mod diarize;
mod echo_dedup;
mod glass;
mod ics;
mod memory;
mod models;
mod plugins;
mod storage;
mod transcribe;
mod tray;
mod ui;

use crate::benchmark::{render_benchmark_markdown, run_pipeline_benchmark};
use crate::brand::{build_window_icon, APP_NAME, APP_TAGLINE};
use crate::config::load_config;
use crate::ui::TranscribeApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // CLI mode: `waffle --benchmark` runs the reproducible pure-Rust benchmark suite & writes BENCHMARKS.md
    if args.iter().any(|a| a == "--benchmark") {
        let report = run_pipeline_benchmark();
        let md = render_benchmark_markdown(&report);
        if let Err(e) = std::fs::write("BENCHMARKS.md", &md) {
            eprintln!("Warning: could not write BENCHMARKS.md: {}", e);
        }
        println!("{}", md);
        return Ok(());
    }

    // CLI device probe: `waffle --devices` lists Windows WASAPI mics & loopbacks
    if args.iter().any(|a| a == "--devices") {
        let devs = audio::list_audio_devices();
        println!("Default Mic:    {:?}", devs.default_input);
        println!("Default Output: {:?}", devs.default_output);
        println!("Input Devices:");
        for d in &devs.input_devices {
            println!("  - {}", d);
        }
        println!("Output Loopback Devices:");
        for d in &devs.output_loopback_devices {
            println!("  - {}", d);
        }
        return Ok(());
    }

    // CLI provider probe: `waffle --providers` shows detected subscriptions & local AI runtimes
    if args.iter().any(|a| a == "--providers") {
        let cfg = load_config();
        let providers = ai::probe_connected_providers(&cfg);
        println!("=== Waffle Connected AI Providers & Local Runtimes ===");
        for p in providers {
            let mark = if p.detected { "[CONNECTED]" } else { "[offline]  " };
            println!("{} {} — {}", mark, p.kind.label(), p.detail);
        }
        return Ok(());
    }

    let cfg = load_config();
    let launch_mini = args.iter().any(|a| a == "--mini") || cfg.start_in_mini_popup;

    // Transparent + frameless viewport enables true Windows 11 Acrylic/Mica frosted glass
    // and modern custom-chrome window design (no legacy OS titlebar).
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("{} — {}", APP_NAME, APP_TAGLINE))
        .with_icon(build_window_icon())
        .with_transparent(true)
        .with_decorations(false);

    if launch_mini {
        viewport = viewport
            .with_inner_size([436.0, 148.0])
            .with_min_inner_size([380.0, 138.0])
            .with_always_on_top();
    } else {
        viewport = viewport
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([900.0, 600.0]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(TranscribeApp::new(cc, launch_mini)))),
    )
}
