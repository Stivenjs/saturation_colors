#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod application;
mod domain;
mod error;
mod memory;
mod platform;
mod tray;

use app::ColorApp;

fn main() -> eframe::Result {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("saturation_colors=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    if std::env::args_os().any(|argument| argument == "--restore-pending") {
        if let Err(error) = platform::recover_pending_display_filter() {
            tracing::error!(%error, "no se pudo restaurar el filtro pendiente al iniciar Windows");
            std::process::exit(1);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Saturation Colors",
        options,
        Box::new(|creation_context| Ok(Box::new(ColorApp::new(creation_context)))),
    )
}
