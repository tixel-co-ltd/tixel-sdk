use std::time::Duration;

use tixel_binding_rt::Client;
use tixel_rs::commands::{Modulation, ReadFirmwareVersion, SetSilencer};
use tixel_rs::geometry::{Geometry, Tixel};
use tixel_rs::value::SamplingConfig;
use tixel_rs::{Error, Frames, Interface, TransportOption};
use tixel_rs_firmware_emulator::UdpEmulator;

const PATIENCE: Duration = Duration::from_secs(10);

async fn open(units: usize) -> (Client, tokio::task::JoinHandle<()>) {
    let emulator = UdpEmulator::bind(units, 0).await.unwrap();
    let port = emulator.port().unwrap();
    let serving = tokio::spawn(async move {
        let _ = emulator.run().await;
    });
    let geometry = Geometry::new(vec![Tixel::default(); units]);
    let option = TransportOption {
        iface: Interface::Loopback(port),
        ..TransportOption::default()
    };
    let client = tokio::time::timeout(PATIENCE, Client::open(&geometry, &option))
        .await
        .unwrap()
        .unwrap();
    (client, serving)
}

fn modulation(client: &Client) -> Frames {
    Frames::encode(
        client.geometry(),
        Modulation::new(SamplingConfig::FREQ_4K, &[0x80; 2000]),
    )
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_calls_each_get_the_result_of_their_own_frames() {
    let (client, serving) = open(2).await;
    let (first, third) = (modulation(&client), modulation(&client));
    let second = Frames::encode(client.geometry(), SetSilencer::default()).unwrap();

    let (first, second, third) = tokio::time::timeout(PATIENCE, async {
        tokio::join!(
            async { client.submit(&first).await?.await },
            client.send(&second),
            client.send(&third),
        )
    })
    .await
    .unwrap();

    first.unwrap();
    second.unwrap();
    third.unwrap();
    let versions = tokio::time::timeout(PATIENCE, client.controller().send(ReadFirmwareVersion))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(versions.len(), 2);
    serving.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_call_does_not_hold_back_the_calls_after_it() {
    let (client, serving) = open(1).await;
    let frames = modulation(&client);

    for _ in 0..3 {
        let _ = tokio::time::timeout(Duration::ZERO, client.send(&frames)).await;
    }

    let sent: Result<(), Error> = tokio::time::timeout(PATIENCE, client.send(&frames))
        .await
        .unwrap();
    sent.unwrap();
    serving.abort();
}
