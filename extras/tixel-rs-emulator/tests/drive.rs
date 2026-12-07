use std::time::Duration;

use tixel_rs::Error;
use tixel_rs::commands::{FixedCompletionTime, Modulation, Pattern, SetSilencer};
use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::protocol::ErrorKind;
use tixel_rs::value::{Emission, Intensity, Phase, SamplingConfig};

use tixel_rs_emulator::{Emulator, EmulatorError, RawColumn};

#[tokio::test]
async fn records_phase_passthrough_with_silencer_disabled() {
    let emulator = Emulator::new(Geometry::new(vec![Tixel::default()]));
    let emissions = vec![
        vec![
            Emission {
                phase: Phase(0x20),
                intensity: Intensity::MAX,
            };
            Tixel::NUM_TRANSDUCERS
        ];
        1
    ];

    let record = emulator
        .record(async |r| {
            r.send(SetSilencer::disable()).await?;
            r.send(Pattern::new(&emissions)).await?;
            r.tick(2 * ULTRASOUND_PERIOD)?;
            Ok(())
        })
        .await
        .unwrap();

    assert_eq!(record.num_transducers(), Tixel::NUM_TRANSDUCERS);
    assert_eq!(record.num_samples(), 2);
    assert_eq!(
        record.end().checked_sub(record.start()),
        Some(2 * ULTRASOUND_PERIOD)
    );
    let phase = record.phase();
    assert_eq!(phase.rows, Tixel::NUM_TRANSDUCERS);
    assert_eq!(phase.columns.len(), 2);
    for (_, column) in &phase.columns {
        let RawColumn::U8(values) = column else {
            panic!("phase column must be u8");
        };
        assert!(values.iter().all(|&v| v == 0x20));
    }
    let RawColumn::U8(pulse_width) = &record.pulse_width().columns[1].1 else {
        panic!("pulse width column must be u8");
    };
    assert!(pulse_width.iter().all(|&w| w == 128));
}

#[tokio::test]
async fn transducer_table_shape() {
    let emulator = Emulator::new(Geometry::new(vec![Tixel::default(), Tixel::default()]));
    let table = emulator.transducer_table();
    assert_eq!(table.rows, 2 * Tixel::NUM_TRANSDUCERS);
    assert_eq!(table.columns.len(), 8);
}

#[tokio::test]
async fn tick_must_be_multiple_of_ultrasound_period() {
    let emulator = Emulator::new(Geometry::new(vec![Tixel::default()]));
    let result = emulator
        .record(async |r| {
            r.tick(Duration::from_nanos(1))?;
            Ok(())
        })
        .await;
    assert!(matches!(result, Err(EmulatorError::InvalidTick)));
}

#[tokio::test]
async fn waves_that_pass_inside_the_controller_are_recorded() {
    let emulator = Emulator::new(Geometry::new(vec![Tixel::default()]));
    let record = emulator
        .record(async |r| {
            r.controller().realign().await?;
            Ok(())
        })
        .await
        .unwrap();
    assert!(record.num_samples() > 0);
}

#[tokio::test]
async fn send_reports_a_frame_the_firmware_rejects() {
    let emulator = Emulator::new(Geometry::new(vec![Tixel::default(), Tixel::default()]));
    let modulation = vec![0xFF, 0xFF];

    let result = emulator
        .record(async |r| {
            r.send(Modulation::new(SamplingConfig::FREQ_4K, &modulation))
                .await?;
            r.send(SetSilencer::new(FixedCompletionTime {
                intensity: 20 * ULTRASOUND_PERIOD,
                phase: 40 * ULTRASOUND_PERIOD,
                strict_mode: true,
            }))
            .await?;
            Ok(())
        })
        .await;

    match result {
        Err(EmulatorError::Tixel(Error::DeviceError { device, kind })) => {
            assert_eq!(device, 0);
            assert_eq!(kind, ErrorKind::InvalidSilencerSetting);
        }
        Err(e) => panic!("unexpected error: {e}"),
        Ok(_) => panic!("the strict silencer was accepted"),
    }
}
