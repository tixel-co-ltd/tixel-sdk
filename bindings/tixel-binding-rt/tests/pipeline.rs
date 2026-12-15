use std::sync::Arc;
use std::time::Duration;

use tixel_binding_rt::{Client, DeviceRequest, Payload, Reply, Request, Target};
use tixel_rs::commands::{Modulation, SetSilencer};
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

fn modulation(client: &Client) -> Payload {
    Payload::Frames(Arc::new(
        Frames::encode(
            client.geometry(),
            Modulation::new(SamplingConfig::FREQ_4K, &[0x80; 2000]),
        )
        .unwrap(),
    ))
}

fn to(device: Option<usize>, payload: Payload) -> Target {
    Target::new(device, payload).unwrap()
}

const READ_FIRMWARE_VERSION: Payload =
    Payload::Request(Request::Device(DeviceRequest::ReadFirmwareVersion));

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_calls_each_get_the_result_of_their_own_frames() {
    let (client, serving) = open(2).await;
    let (first, third) = (modulation(&client), modulation(&client));
    let (first, third) = (to(None, first), to(Some(1), third));
    let second = to(
        None,
        Payload::Frames(Arc::new(
            Frames::encode(client.geometry(), SetSilencer::default()).unwrap(),
        )),
    );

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
    let versions = tokio::time::timeout(PATIENCE, client.send(&to(None, READ_FIRMWARE_VERSION)))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(versions, Reply::FirmwareVersion(v) if v.len() == 2));
    assert!(matches!(
        client.send(&to(Some(2), READ_FIRMWARE_VERSION)).await,
        Err(Error::InvalidDeviceIndex(2))
    ));
    assert!(Target::new(Some(0), Payload::Request(Request::Synchronize)).is_none());
    assert!(matches!(
        client
            .send(&to(None, Payload::Request(Request::Synchronize)))
            .await,
        Ok(Reply::Done)
    ));
    serving.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_call_does_not_hold_back_the_calls_after_it() {
    let (client, serving) = open(1).await;
    let frames = to(None, modulation(&client));

    for _ in 0..3 {
        let _ = tokio::time::timeout(Duration::ZERO, client.send(&frames)).await;
    }

    let sent = tokio::time::timeout(PATIENCE, client.send(&frames))
        .await
        .unwrap();
    assert!(matches!(sent, Ok(Reply::Done)));
    serving.abort();
}
