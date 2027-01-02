mod stats;
mod wire;

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result, anyhow, ensure};
use clap::Parser;
use tixel_firmware_protocol::{
    array::{
        self, ArrayInstruction, DEFAULT_UART_BAUDRATE, UART_BAUDRATES, UartConfig,
        instruction::WriteModulationBuf,
    },
    gateway::{
        self, MAX_PAYLOAD_SIZE,
        instruction::{ArrayTransact, SetFirmwareConfig},
    },
};
use tixel_rs::{
    Client, ClientOption,
    geometry::{Geometry, Tixel},
};
use tokio::{
    task::JoinSet,
    time::{Instant, timeout},
};

use crate::{
    stats::{Stats, count_per_window},
    wire::Wire,
};

const REPLY_TIMEOUT: Duration = Duration::from_secs(2);
const THROUGHPUT_WINDOW: Duration = Duration::from_millis(100);
const IN_FLIGHT: usize = 8;

#[derive(Parser)]
#[command(about = "Measure the communication latency and throughput")]
struct Cli {
    #[arg(long, help = "Network interface name. Autodetected when omitted")]
    interface: Option<String>,
    #[arg(long, default_value_t = 1, help = "Number of devices")]
    devices: usize,
    #[arg(
        long,
        default_value_t = 5,
        value_parser = clap::value_parser!(u64).range(1..),
        help = "Seconds spent on each measurement"
    )]
    duration: u64,
    #[arg(
        long,
        default_value_t = DEFAULT_UART_BAUDRATE,
        value_parser = parse_baudrate,
        help = "UART baudrate used during the measurement"
    )]
    baudrate: u32,
    #[arg(
        long,
        default_value_t = 0b000,
        value_parser = clap::value_parser!(u8).range(0..=4),
        help = "UART receive FIFO level used during the measurement"
    )]
    rx_fifo_level: u8,
}

fn parse_baudrate(arg: &str) -> Result<u32, String> {
    arg.parse()
        .ok()
        .filter(|baudrate| UART_BAUDRATES.contains(baudrate))
        .ok_or_else(|| format!("must be one of {UART_BAUDRATES:?}"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Cli::parse();
    let geometry = Geometry::new(vec![Tixel::default(); args.devices]);
    let option = ClientOption {
        iface: args.interface.into(),
        ..Default::default()
    };
    let client = Client::open(&geometry, option)
        .await
        .context("opening the devices failed")?;
    let bench = Bench {
        client: Arc::new(client),
        duration: Duration::from_secs(args.duration),
    };

    set_array_config(
        &bench.client,
        UartConfig::new(args.baudrate, args.rx_fifo_level).unwrap(),
    )
    .await?;
    let result = measure(&bench, args.devices, args.baudrate).await;
    let restored = set_array_config(&bench.client, UartConfig::default()).await;
    result.and(restored)
}

async fn set_array_config(client: &Client, uart: UartConfig) -> Result<()> {
    client
        .send(SetFirmwareConfig { uart })
        .await
        .context("setting array config failed; the arrays were reset")?;
    Ok(())
}

async fn measure(bench: &Bench, devices: usize, baudrate: u32) -> Result<()> {
    println!("UART baudrate: {baudrate} bps");
    println!("Throughput counts the payload of one device. Efficiency is mean / wire limit.");
    println!(
        "{:<14} {:>6} {:<17} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9} {:>10}",
        "target", "size", "metric", "mean", "p50", "p99", "min", "max", "wire", "efficiency"
    );
    bench
        .run(
            "Gateway Echo",
            MAX_PAYLOAD_SIZE,
            Wire::gateway(MAX_PAYLOAD_SIZE, devices),
            gateway_echo::<MAX_PAYLOAD_SIZE>,
        )
        .await?;
    bench
        .run(
            "Array Echo",
            68,
            Wire::array_echo(68, devices, baudrate),
            array_echo::<68>,
        )
        .await?;
    bench
        .run(
            "Array Write",
            WriteModulationBuf::MAX_CHUNK_SIZE,
            Wire::array_write(WriteModulationBuf::MAX_CHUNK_SIZE, devices, baudrate),
            array_write,
        )
        .await
}

async fn gateway_echo<const N: usize>(client: Arc<Client>, seed: u8) -> Result<()> {
    let data = std::array::from_fn(|i| seed.wrapping_add(i as u8));
    let replies = client.send(gateway::instruction::Echo::<N>(data)).await?;
    ensure!(replies.iter().all(|r| *r == data), "corrupted reply");
    Ok(())
}

async fn send_array<I>(client: &Client, instruction: I) -> Result<Vec<I::Response>>
where
    I: ArrayInstruction + Copy + Send + 'static,
{
    client
        .send(ArrayTransact::broadcast(instruction))
        .await?
        .into_iter()
        .enumerate()
        .flat_map(|(device, lanes)| lanes.into_iter().flatten().map(move |r| (device, r)))
        .map(|(device, reply)| {
            reply
                .into_result()
                .map_err(|kind| anyhow!("device {device} returned {kind:?}"))
        })
        .collect()
}

async fn array_echo<const N: usize>(client: Arc<Client>, seed: u8) -> Result<()> {
    let data = std::array::from_fn(|i| seed.wrapping_add(i as u8));
    let replies = send_array(&client, array::instruction::Echo::<N>(data)).await?;
    ensure!(replies.iter().all(|r| *r == data), "corrupted reply");
    Ok(())
}

async fn array_write(client: Arc<Client>, seed: u8) -> Result<()> {
    let data: [u8; WriteModulationBuf::MAX_CHUNK_SIZE] =
        std::array::from_fn(|i| seed.wrapping_add(i as u8));
    send_array(&client, WriteModulationBuf::new(0, &data)).await?;
    Ok(())
}

#[derive(Default)]
struct Outcome {
    completed: Vec<(Instant, Instant)>,
    errors: Vec<anyhow::Error>,
}

struct Bench {
    client: Arc<Client>,
    duration: Duration,
}

impl Bench {
    async fn run<F, Fut>(&self, target: &str, size: usize, wire: Wire, echo: F) -> Result<()>
    where
        F: Fn(Arc<Client>, u8) -> Fut + Copy + Send + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let (_, outcome) = self.drive(1, echo).await?;
        let latencies = outcome
            .completed
            .iter()
            .map(|(sent, received)| (*received - *sent).as_secs_f64() * 1e6)
            .collect();
        report(
            target,
            size,
            "latency [us]",
            latencies,
            wire.latency_us,
            None,
        );
        report_errors(&outcome);

        let (started, outcome) = self.drive(IN_FLIGHT, echo).await?;
        let completions = outcome
            .completed
            .iter()
            .map(|(_, received)| *received - started);
        let to_mbps = (wire.payload_bytes * 8) as f64 / THROUGHPUT_WINDOW.as_micros() as f64;
        let throughputs = count_per_window(completions, THROUGHPUT_WINDOW, self.duration)
            .into_iter()
            .map(|count| count as f64 * to_mbps)
            .collect::<Vec<_>>();
        let limit = wire.throughput_mbps();
        let mean = throughputs.iter().sum::<f64>() / throughputs.len() as f64;
        report(
            target,
            size,
            "throughput [Mbps]",
            throughputs,
            limit,
            Some(mean / limit * 100.0),
        );
        report_errors(&outcome);
        Ok(())
    }

    async fn drive<F, Fut>(&self, in_flight: usize, echo: F) -> Result<(Instant, Outcome)>
    where
        F: Fn(Arc<Client>, u8) -> Fut + Copy + Send + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        let started = Instant::now();
        let deadline = started + self.duration;
        let mut workers = JoinSet::new();
        for worker in 0..in_flight {
            let client = self.client.clone();
            workers.spawn(async move {
                let mut outcome = Outcome::default();
                let mut seed = worker as u8;
                while Instant::now() < deadline {
                    let sent = Instant::now();
                    match timeout(REPLY_TIMEOUT, echo(client.clone(), seed)).await {
                        Ok(Ok(())) => outcome.completed.push((sent, Instant::now())),
                        Ok(Err(e)) => outcome.errors.push(e),
                        Err(e) => outcome.errors.push(e.into()),
                    }
                    seed = seed.wrapping_add(in_flight as u8);
                }
                outcome
            });
        }
        let mut total = Outcome::default();
        while let Some(outcome) = workers.join_next().await {
            let outcome = outcome?;
            total.completed.extend(outcome.completed);
            total.errors.extend(outcome.errors);
        }
        Ok((started, total))
    }
}

fn report(
    target: &str,
    size: usize,
    metric: &str,
    samples: Vec<f64>,
    wire: f64,
    efficiency: Option<f64>,
) {
    let Some(s) = Stats::new(samples) else {
        println!("{target:<14} {size:>4} B {metric:<17} no reply");
        return;
    };
    let efficiency = efficiency.map_or("-".to_string(), |e| format!("{e:.1} %"));
    println!(
        "{target:<14} {size:>4} B {metric:<17} {:>9.2} {:>9.2} {:>9.2} {:>9.2} {:>9.2} {wire:>9.2} {efficiency:>10}",
        s.mean, s.p50, s.p99, s.min, s.max
    );
}

fn report_errors(outcome: &Outcome) {
    if let Some(first) = outcome.errors.first() {
        let failed = outcome.errors.len();
        let total = failed + outcome.completed.len();
        println!("  {failed} of {total} requests failed, first: {first:#}");
    }
}
