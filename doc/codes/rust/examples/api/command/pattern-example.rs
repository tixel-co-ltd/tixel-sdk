use tixel_rs::Client;
use tixel_rs::commands::Pattern;
use tixel_rs::geometry::{Geometry, Tixel, offset};
use tixel_rs::udp::TransportOption;
use tixel_rs::units::{m, mm, s};
use tixel_rs_pattern::{FocusOption, focus, wavelength};

// HIDE
#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // HIDE_END
    let geometry = Geometry::new(vec![Tixel::default()]);
    let option = TransportOption::default();
    let mut client = Client::open(&geometry, &option).await?;

    let mut emissions = geometry.pattern_buffer();
    focus(
        &geometry,
        geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
        wavelength(340.0 * m / s),
        &FocusOption::default(),
        &mut emissions,
    );

    client.send(Pattern::new(&emissions)).await?;

    client.send(Pattern::new(&geometry.pattern_buffer())).await?;

    // HIDE
    Ok(())
}
// HIDE_END
