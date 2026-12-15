use tixel_rs::Client;
use tixel_rs::commands::Pattern;
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{m, mm, s};
use tixel_rs::value::Intensity;
use tixel_rs_pattern::{focus, wavelength};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let client = Client::open(&geometry, &option).await?;

    let mut phases = geometry.phase_buffer();
    focus(
        &geometry,
        geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
        wavelength(340.0 * m / s),
        &mut phases,
    );

    client
        .send(Pattern::new(&phases, Intensity::MAX))
        .await?
        .await?;

    client
        .send(Pattern::new(&geometry.phase_buffer(), Intensity::MIN))
        .await?
        .await?;

    // HIDE
    Ok(())
}
// HIDE_END
