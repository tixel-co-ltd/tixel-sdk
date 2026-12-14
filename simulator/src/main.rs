mod app;
mod emulator;
mod geometry;
#[cfg(test)]
mod harness;
mod render;
mod settings;

use anyhow::{Context, Result};
use clap::Parser;
use eframe::egui;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::protocol::TIXEL_UDP_PORT;
use tracing_subscriber::EnvFilter;

use crate::app::SimulatorApp;
use crate::emulator::Emulator;

#[derive(Parser)]
#[command(about = "Serve emulated Tixel Units on [::1] and draw the sound field they emit")]
struct Args {
    #[arg(
        long,
        default_value_t = TIXEL_UDP_PORT,
        value_parser = clap::value_parser!(u16).range(1..),
        help = "Port that stands in for ff02::1"
    )]
    port: u16,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let args = Args::parse();

    let geometry = Geometry::new(vec![Tixel::default()]);
    let emulator = Emulator::new(args.port, geometry.num_devices())
        .context("binding the emulated Units; is another simulator or udp-emulator running?")?;
    let interface = if emulator.port() == TIXEL_UDP_PORT {
        "loopback".to_owned()
    } else {
        format!("loopback:{}", emulator.port())
    };
    tracing::info!(
        "emulated Units on [::1]:{}; connect with the interface `{interface}` and set the geometry in the Geometry tab",
        emulator.port()
    );

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 860.0])
        .with_min_inner_size([640.0, 480.0])
        .with_title("Tixel Simulator");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "tixel-simulator",
        options,
        Box::new(move |cc| Ok(Box::new(SimulatorApp::new(cc, emulator, &geometry)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
