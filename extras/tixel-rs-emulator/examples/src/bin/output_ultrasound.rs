use anyhow::Result;
use textplots::{Chart, Plot, Shape};

use tixel_rs::commands::{Pattern, SetSilencer};
use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::{Emission, Intensity, Phase};

use tixel_rs_emulator::{Emulator, RawColumn, RawFrame};

const PLOT_SAMPLES: usize = 256 * 30;

fn transducer0(frame: &RawFrame) -> Vec<f32> {
    frame
        .columns
        .iter()
        .filter_map(|(_, column)| match column {
            RawColumn::F32(v) => v.first().copied(),
            RawColumn::U8(_) | RawColumn::U16(_) => None,
        })
        .collect()
}

fn lineplot(title: &str, samples: &[f32]) {
    let points: Vec<(f32, f32)> = samples
        .iter()
        .take(PLOT_SAMPLES)
        .enumerate()
        .map(|(i, &v)| (i as f32, v))
        .collect();
    println!("{title}");
    Chart::new(220, 50, 0.0, PLOT_SAMPLES as f32)
        .lineplot(&Shape::Lines(&points))
        .display();
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let geometry = Geometry::new(vec![Tixel::default()]);

    let mut emissions = geometry.pattern_buffer();
    for slot in &mut emissions {
        slot.fill(Emission {
            phase: Phase(64),
            intensity: Intensity::MAX,
        });
    }

    let emulator = Emulator::new(geometry);
    let record = emulator
        .record(async |r| {
            r.send((SetSilencer::disable(), Pattern::new(&emissions)))
                .await?;
            r.tick(ULTRASOUND_PERIOD * 30)?;
            Ok(())
        })
        .await?;

    lineplot(
        "output voltage [V] (transducer 0)",
        &transducer0(&record.output_voltage()),
    );
    lineplot(
        "emitted ultrasound [a.u.] (transducer 0)",
        &transducer0(&record.output_ultrasound()),
    );
    Ok(())
}
