use std::time::Duration;

use anyhow::Result;

use tixel_rs::commands::{Pattern, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::units::{m, mm, s};
use tixel_rs_emulator::{AxisOrder, Emulator, Grid, InstantRecordOption, RmsRecordOption};
use tixel_rs_pattern::{FocusOption, focus, wavelength};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let mut emissions = geometry.pattern_buffer();
    focus(
        &geometry,
        target,
        wavelength(340.0 * m / s),
        &FocusOption::default(),
        &mut emissions,
    );

    // ANCHOR: record
    let emulator = Emulator::new(geometry);
    let record = emulator
        .record(async |r| {
            r.send((SetSilencer::disable(), Pattern::new(&emissions)))
                .await?;
            r.tick(Duration::from_millis(1))?;
            Ok(())
        })
        .await?;
    // ANCHOR_END: record

    // ANCHOR: transducer
    let table = emulator.transducer_table();
    dbg!(table);
    // ANCHOR_END: transducer

    // ANCHOR: emission
    let phase = record.phase();
    dbg!(phase);

    let pulse_width = record.pulse_width();
    dbg!(pulse_width);
    // ANCHOR_END: emission

    // ANCHOR: output
    let voltage = record.output_voltage();
    dbg!(voltage.rows, voltage.columns.len());

    let ultrasound = record.output_ultrasound();
    dbg!(ultrasound.rows, ultrasound.columns.len());
    // ANCHOR_END: output

    let range = Grid {
        x: (target.x - 20.0)..=(target.x + 20.0),
        y: (target.y - 20.0)..=(target.y + 20.0),
        z: target.z..=target.z,
        resolution: 1.0,
        order: AxisOrder::XYZ,
    };
    // ANCHOR: points
    let rms = record.sound_field(range.clone(), RmsRecordOption::default())?;
    let observe_points = rms.observe_points();
    dbg!(observe_points);
    // ANCHOR_END: points

    // ANCHOR: rms
    let mut rms = record.sound_field(range.clone(), RmsRecordOption::default())?;
    rms.skip(Duration::from_micros(975))?;
    let field = rms.next(Duration::from_micros(25))?;
    dbg!(field);
    // ANCHOR_END: rms

    // ANCHOR: instant
    let mut instant = record.sound_field(
        range,
        InstantRecordOption {
            time_step: Duration::from_micros(1),
            ..Default::default()
        },
    )?;
    instant.skip(Duration::from_micros(900))?;
    let field = instant.next(Duration::from_micros(25))?;
    dbg!(field);
    // ANCHOR_END: instant

    Ok(())
}
