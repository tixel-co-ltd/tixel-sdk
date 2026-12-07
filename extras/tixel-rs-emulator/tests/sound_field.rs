use std::time::Duration;

use tixel_rs::commands::{Pattern, SetSilencer};
use tixel_rs::common::ULTRASOUND_PERIOD;
use tixel_rs::geometry::{Geometry, Point3, Tixel};
use tixel_rs::offset;
use tixel_rs::units::{m, mm, s};
use tixel_rs_emulator::{
    Emulator, EmulatorError, InstantRecordOption, RawColumn, RawFrame, Record, RmsRecordOption,
};

async fn record_focus(geometry: &Geometry, target: Point3<f32>, duration: Duration) -> Record {
    let mut phases = geometry.phase_buffer();
    let intensities = geometry.intensity_buffer();
    tixel_rs_pattern::focus(
        geometry,
        target,
        tixel_rs_pattern::wavelength(340.0 * m / s),
        &mut phases,
    );
    Emulator::new(geometry.clone())
        .record(async |r| {
            r.send((SetSilencer::disable(), Pattern::new(&phases, &intensities)))
                .await?;
            r.tick(duration)?;
            Ok(())
        })
        .await
        .unwrap()
}

fn row(frame: &RawFrame, column: usize) -> Vec<f32> {
    match &frame.columns[column].1 {
        RawColumn::F32(v) => v.clone(),
        RawColumn::U8(_) | RawColumn::U16(_) => panic!("sound field columns must be f32"),
    }
}

fn last_rms(record: &Record, points: Vec<Point3<f32>>) -> Vec<f32> {
    let mut rms = record
        .sound_field(points, RmsRecordOption::default())
        .unwrap();
    let last = u32::try_from(record.num_samples() - 1).unwrap();
    rms.skip(ULTRASOUND_PERIOD * last).unwrap();
    row(&rms.next(ULTRASOUND_PERIOD).unwrap(), 0)
}

fn focus_target(geometry: &Geometry) -> Point3<f32> {
    geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
}

#[tokio::test]
async fn the_rms_field_peaks_at_the_focus() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let target = focus_target(&geometry);
    let record = record_focus(&geometry, target, Duration::from_micros(500)).await;

    for axis in 0..3 {
        let line = (-20..=20)
            .map(|i| {
                let mut p = target;
                p[axis] += i as f32 * 2.0;
                p
            })
            .collect();
        let field = last_rms(&record, line);
        let peak = field
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        let tolerance = if axis == 2 { 5 } else { 1 };
        assert!(
            peak.abs_diff(20) <= tolerance,
            "axis {axis}: peak at {peak}"
        );
    }
}

#[tokio::test]
async fn the_rms_at_the_focus_is_the_in_phase_sum_of_p0_over_r() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let target = focus_target(&geometry);
    let record = record_focus(&geometry, target, ULTRASOUND_PERIOD).await;
    let expected: f32 = geometry
        .iter()
        .flat_map(|device| device.positions().iter())
        .map(|p| tixel_rs_pattern_holo::P0 / (target - p).norm())
        .sum();
    let rms = last_rms(&record, vec![target])[0];
    assert!((rms / expected - 1.0).abs() < 0.01, "{rms} {expected}");
}

#[tokio::test]
async fn the_instant_field_oscillates_at_the_carrier_with_the_rms_times_root_two() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let target = focus_target(&geometry);
    let record = record_focus(&geometry, target, Duration::from_millis(3)).await;
    let rms = last_rms(&record, vec![target])[0];

    let mut instant = record
        .sound_field(target, InstantRecordOption::default())
        .unwrap();
    instant.skip(Duration::from_micros(2500)).unwrap();
    let frame = instant.next(4 * ULTRASOUND_PERIOD).unwrap();
    assert_eq!(frame.columns.len(), 100);
    let wave: Vec<f32> = (0..frame.columns.len())
        .map(|i| row(&frame, i)[0])
        .collect();

    let crossings = wave
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    assert_eq!(crossings, 8, "{wave:?}");
    let peak = wave.iter().fold(0.0f32, |acc, v| acc.max(v.abs()));
    assert!(
        (peak / (rms * 2f32.sqrt()) - 1.0).abs() < 0.03,
        "{peak} {rms}"
    );
}

#[tokio::test]
async fn a_range_past_the_record_is_not_recorded() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let target = focus_target(&geometry);
    let record = record_focus(&geometry, target, 2 * ULTRASOUND_PERIOD).await;
    let mut rms = record
        .sound_field(target, RmsRecordOption::default())
        .unwrap();
    assert!(matches!(
        rms.next(3 * ULTRASOUND_PERIOD),
        Err(EmulatorError::NotRecorded)
    ));
    assert!(matches!(
        rms.next(Duration::from_micros(1)),
        Err(EmulatorError::InvalidDuration)
    ));
}

#[tokio::test]
async fn a_time_step_finer_than_a_slot_stays_inside_the_cache() {
    let geometry = Geometry::new(vec![Tixel::default()]);
    let target = focus_target(&geometry);
    let record = record_focus(&geometry, target, 4 * ULTRASOUND_PERIOD).await;
    let point = geometry[0].positions()[0] + tixel_rs::Vector3::new(0.0, 0.0, 8.5082);
    let mut instant = record
        .sound_field(
            point,
            InstantRecordOption {
                time_step: Duration::from_nanos(25),
                ..Default::default()
            },
        )
        .unwrap();
    let frame = instant.next(4 * ULTRASOUND_PERIOD).unwrap();
    assert_eq!(frame.columns.len(), 4000);
}
