use tixel_rs::Client;
use tixel_rs::commands::{PatternStm, PatternStmOption};
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{Hz, m, mm, s};
use tixel_rs::value::{Intensity, SamplingConfig};
use tixel_rs_pattern::{focus, wavelength};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm);
    let wavelength = wavelength(340.0 * m / s);
    let phases = (0..200)
        .map(|i| {
            let theta = 2.0 * std::f32::consts::PI * i as f32 / 200.0;
            let target =
                center + offset(30.0 * theta.cos() * mm, 30.0 * theta.sin() * mm, 0.0 * mm);
            let mut buffer = geometry.phase_buffer();
            focus(&geometry, target, wavelength, &mut buffer);
            buffer
        })
        .collect::<Vec<_>>();

    client
        .send(PatternStm::new(
            SamplingConfig::from_freq(1.0 * Hz * phases.len() as f32)?,
            &phases,
            Intensity::MAX,
            PatternStmOption::default(),
        ))
        .await?
        .await?;

    // HIDE
    Ok(())
}
// HIDE_END
