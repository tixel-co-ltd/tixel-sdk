use anyhow::Result;

use tixel_rs::commands::{Pattern, SetSilencer};
use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::offset;
use tixel_rs::units::{m, mm, s};

use tixel_rs_emulator::{AxisOrder, Emulator, Grid, RmsRecordOption};

#[path = "../plot.rs"]
mod plot;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let mut phases = geometry.phase_buffer();
    let intensities = geometry.intensity_buffer();
    tixel_rs_pattern::focus(
        &geometry,
        target,
        tixel_rs_pattern::wavelength(340.0 * m / s),
        &mut phases,
    );

    let emulator = Emulator::new(geometry);
    let record = emulator
        .record(async |r| {
            r.send((SetSilencer::disable(), Pattern::new(&phases, &intensities)))
                .await?;
            r.tick(ULTRASOUND_PERIOD)?;
            Ok(())
        })
        .await?;

    println!("calculating RMS sound field around the focus...");
    let mut rms = record.sound_field(
        Grid {
            x: (target.x - 20.0)..=(target.x + 20.0),
            y: (target.y - 20.0)..=(target.y + 20.0),
            z: target.z..=target.z,
            resolution: 1.0,
            order: AxisOrder::XYZ,
        },
        RmsRecordOption::default(),
    )?;

    let points = rms.observe_points();
    let field = rms.next(ULTRASOUND_PERIOD)?;

    let csv = std::env::temp_dir().join("tixel_emulator_rms.csv");
    plot::save_csv(&csv, &[&points, &field])?;
    println!("saved: {}", csv.display());

    plot::visualize(&csv);
    Ok(())
}
