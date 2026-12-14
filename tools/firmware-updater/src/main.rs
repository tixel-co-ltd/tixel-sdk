mod array;
mod flash;
mod gateway;
mod release;
mod report;
mod retry;

use std::future::Future;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::Parser;
use tixel_firmware_bundle::{FirmwareBundle, FirmwareSection, VersionTriple};
use tixel_rs::{Controller, Geometry, geometry::Tixel, instruction};
use tixel_rs::{Interface, Transport, TransportOption};
use tixel_rs_core::protocol::FirmwareVersion;

use array::{ARRAY_INIT_TIMEOUT, update_array};
use flash::FIRMWARE_BUF_SIZE;
use gateway::update_gateway;
use report::log;
use retry::send_with_retry;

const SEND_TIMEOUT: Duration = Duration::from_millis(1500);
const UPDATE_FIRMWARE_TIMEOUT: Duration = Duration::from_secs(60);
const RESTART_WEIGHT: u64 = 10;
const ARRAY_FIXED_STEPS: u64 = 3 + RESTART_WEIGHT;

#[derive(Parser)]
#[command(name = "tixel-firmware-updater", about = "Tixel firmware updater")]
struct Cli {
    /// Path to the firmware bundle file (.txlfw)
    #[arg(required_unless_present_any = ["version", "list"], conflicts_with = "version")]
    bundle: Option<PathBuf>,

    #[arg(
        long,
        help = "Download this firmware release (e.g. 0.1.0) from GitHub instead of a local bundle"
    )]
    version: Option<String>,

    #[arg(
        long,
        requires = "version",
        help = "Download the release again even if it is cached"
    )]
    force_download: bool,

    #[arg(
        long,
        exclusive = true,
        help = "Print the firmware versions released on GitHub, newest first"
    )]
    list: bool,

    /// Network interface name (e.g. enp7s0). Autodetected when omitted.
    #[arg(long)]
    interface: Option<String>,

    /// Number of devices on the chain.
    #[arg(long, default_value_t = 1)]
    devices: usize,

    /// Force update even if version already matches.
    #[arg(long, default_value_t = false)]
    force: bool,

    /// Restart only this device (counted from 0) into the new firmware at the end of the update.
    /// Every device still receives the new firmware, but the others keep running their current
    /// firmware until they restart.
    #[arg(long)]
    device: Option<usize>,

    /// Only print the bundle version and the version every device runs now; update nothing.
    #[arg(long, conflicts_with_all = ["force", "device"])]
    check: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run_cli(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            report::println(format_args!("Error: {e:?}"));
            if let Some(path) = report::path() {
                eprintln!("Full log: {}", path.display());
            }
            ExitCode::FAILURE
        }
    }
}

async fn run_cli(args: Cli) -> Result<()> {
    if args.list {
        for version in release::list()? {
            println!("{version}");
        }
        return Ok(());
    }
    if let Some(device) = args.device
        && device >= args.devices
    {
        bail!(
            "--device {device} is out of range for a chain of {} device(s)",
            args.devices
        );
    }
    let path = match (args.bundle, args.version) {
        (Some(path), _) => path,
        (None, Some(version)) => release::fetch(&version, args.force_download)?,
        (None, None) => bail!("a bundle path or --version is required"),
    };
    if !args.check {
        report::init().context("failed to create the log file")?;
    }
    let bundle = FirmwareBundle::read(
        std::fs::File::open(&path)
            .with_context(|| format!("failed to open firmware bundle: {}", path.display()))?,
    )
    .with_context(|| format!("failed to parse firmware bundle: {}", path.display()))?;

    log!(
        "Loaded bundle {}: built_at=\"{}\"",
        path.display(),
        bundle.built_at
    );

    let option = TransportOption {
        iface: Interface::from(args.interface.as_deref()),
        init_on_open: false,
        ..Default::default()
    };
    let geometry = Geometry::new(vec![Tixel::default(); args.devices]);
    let open = || async {
        Controller::open(&geometry, &option)
            .await
            .context("failed to connect to the devices")
    };

    if args.check {
        return check(&open().await?, &bundle).await;
    }

    report::println(format_args!(
        "Updating to {} (built {})",
        bundle_version(&bundle)?,
        report::built_at(&bundle.built_at)
    ));
    run(open, &bundle, args.force, args.device).await?;
    report::println(format_args!(
        "Update finished. Full log: {}",
        report::path().unwrap_or_default().display()
    ));
    Ok(())
}

async fn run<L, O, F>(
    open: O,
    bundle: &FirmwareBundle,
    force: bool,
    only_unit: Option<usize>,
) -> Result<()>
where
    L: Transport,
    O: Fn() -> F,
    F: Future<Output = Result<Controller<L>>>,
{
    report::status("Connecting to the devices");
    let driver = open().await?;

    let units = driver.units().len() as u64;
    if let Some(section) = &bundle.array {
        report::add_total(ARRAY_FIXED_STEPS + chunks(section));
    }
    if let Some(section) = &bundle.gateway {
        let restarts = only_unit.map_or(units, |_| 1);
        report::add_total(1 + RESTART_WEIGHT * (units + restarts) + chunks(section));
    }

    if let Some(section) = &bundle.array {
        update_array(&driver, section, force).await?;
    } else {
        log!("Step 1/2: not part of this bundle; skipping it.");
    }

    if let Some(section) = &bundle.gateway {
        update_gateway(driver, &open, section, force, only_unit).await?;
    } else {
        log!("Step 2/2: not part of this bundle; skipping it.");
    }

    Ok(())
}

fn chunks(section: &FirmwareSection) -> u64 {
    section.binary.len().div_ceil(FIRMWARE_BUF_SIZE) as u64
}

fn folded<'a>(versions: impl IntoIterator<Item = &'a FirmwareVersion>) -> String {
    let mut versions = versions.into_iter();
    match versions.next() {
        Some(first) if versions.all(|v| v == first) => first.to_string(),
        _ => "mixed".to_string(),
    }
}

fn bundle_version(bundle: &FirmwareBundle) -> Result<FirmwareVersion> {
    let mut versions = [&bundle.gateway, &bundle.array]
        .into_iter()
        .flatten()
        .map(|section| section.version);
    let Some(version) = versions.next() else {
        bail!("the bundle contains no firmware");
    };
    if versions.any(|v| v != version) {
        bail!("the bundle is inconsistent: it carries more than one firmware version");
    }
    Ok(version.into())
}

async fn check<L: Transport>(driver: &Controller<L>, bundle: &FirmwareBundle) -> Result<()> {
    println!("bundle = {}", bundle_version(bundle)?);
    println!("built_at = {}", report::built_at(&bundle.built_at));
    let mut devices = vec![Vec::new(); driver.units().len()];
    if bundle.gateway.is_some() {
        let current = send_with_retry(
            driver,
            || instruction::ReadFirmwareVersion,
            SEND_TIMEOUT,
            "read the current versions",
        )
        .await?;
        for (versions, v) in devices.iter_mut().zip(current) {
            versions.push(v);
        }
    }
    if bundle.array.is_some() {
        send_with_retry(
            driver,
            || instruction::ArrayInit,
            ARRAY_INIT_TIMEOUT,
            "connect to the devices",
        )
        .await?;
        let current = send_with_retry(
            driver,
            || instruction::ArrayReadFirmwareVersion,
            SEND_TIMEOUT,
            "read the current versions",
        )
        .await?;
        for (versions, v) in devices.iter_mut().zip(current) {
            versions.extend(v);
        }
    }
    for (idx, versions) in devices.iter().enumerate() {
        println!("device {idx}: now = {}", folded(versions));
    }
    Ok(())
}

fn triple_eq(v: FirmwareVersion, t: VersionTriple) -> bool {
    v.major == t.major && v.minor == t.minor && v.patch == t.patch
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::net::SocketAddrV6;
    use std::sync::{Arc, Mutex};

    use tixel_rs_core::protocol::{Tag, TixelHeader};
    use tixel_rs_firmware_emulator::{EMULATOR_FIRMWARE_VERSION, EmulatorTransport, unit_addr};

    use super::*;

    const UNITS: usize = 2;

    type Sent = Arc<Mutex<Vec<(Option<usize>, Tag, Vec<u8>)>>>;

    #[derive(Clone)]
    struct Recorder {
        inner: EmulatorTransport,
        sent: Sent,
    }

    impl Transport for Recorder {
        type Instant = u64;
        type Error = Infallible;

        fn now(&self) -> u64 {
            self.inner.now()
        }

        fn signed_nanos_between(earlier: u64, later: u64) -> i128 {
            EmulatorTransport::signed_nanos_between(earlier, later)
        }

        fn after(instant: u64, duration: Duration) -> u64 {
            EmulatorTransport::after(instant, duration)
        }

        fn sleep_until(&self, deadline: u64) -> impl Future<Output = ()> {
            self.inner.sleep_until(deadline)
        }

        fn all_devices_dst(&self) -> SocketAddrV6 {
            self.inner.all_devices_dst()
        }

        fn send_to(
            &self,
            dst: SocketAddrV6,
            datagram: &[u8],
        ) -> impl Future<Output = Result<(), Infallible>> {
            let unit = (0..UNITS).find(|&unit| unit_addr(unit) == *dst.ip());
            let tag = Tag::from(datagram[std::mem::offset_of!(TixelHeader, tag)]);
            let payload = datagram[size_of::<TixelHeader>()..].to_vec();
            self.sent.lock().unwrap().push((unit, tag, payload));
            self.inner.send_to(dst, datagram)
        }

        fn try_recv_from(
            &self,
            buf: &mut [u8],
        ) -> Result<Option<(usize, SocketAddrV6, u64)>, Infallible> {
            self.inner.try_recv_from(buf)
        }

        fn readable(&self) -> impl Future<Output = Result<(), Infallible>> {
            self.inner.readable()
        }
    }

    fn section(version: VersionTriple) -> Option<FirmwareSection> {
        Some(FirmwareSection {
            version,
            binary: vec![0x5A; FIRMWARE_BUF_SIZE + 1],
        })
    }

    fn running() -> VersionTriple {
        EMULATOR_FIRMWARE_VERSION.into()
    }

    fn other() -> VersionTriple {
        let v = running();
        VersionTriple::new(v.major, v.minor, v.patch.wrapping_add(1))
    }

    async fn run_on_emulator(bundle: FirmwareBundle, force: bool) -> (Result<()>, Vec<String>) {
        let recorder = Recorder {
            inner: EmulatorTransport::new(UNITS),
            sent: Sent::default(),
        };
        let geometry = Geometry::new(vec![Tixel::default(); UNITS]);
        let option = TransportOption {
            init_on_open: false,
            ..Default::default()
        };
        let open = || async {
            Controller::open_with(&geometry, recorder.clone(), &option)
                .await
                .context("open")
        };
        let result = run(open, &bundle, force, None).await;
        let steps = recorder
            .sent
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(unit, tag, payload)| {
                let target = unit.map_or("*".to_string(), |unit| unit.to_string());
                match tag {
                    Tag::ArrayFlashFirmware | Tag::GatewayFlashFirmware => {
                        let offset = u32::from_le_bytes(payload[..4].try_into().unwrap());
                        Some(format!("{tag:?}@{offset:#x}"))
                    }
                    Tag::ArrayUpdateFirmware
                    | Tag::ArrayCommitFirmwareUpdate
                    | Tag::GatewayUpdateFirmware
                    | Tag::GatewayCommitFirmwareUpdate
                    | Tag::GatewayResetArray
                    | Tag::GatewayReboot => Some(format!("{tag:?}->{target}")),
                    _ => None,
                }
            })
            .collect();
        (result, steps)
    }

    #[tokio::test(start_paused = true)]
    async fn a_matching_bundle_is_committed_first_and_then_reflashed_in_order_when_forced() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(running()),
            gateway: section(running()),
        };

        let (result, steps) = run_on_emulator(bundle, true).await;

        result.unwrap();
        assert_eq!(
            steps,
            [
                "ArrayCommitFirmwareUpdate->*",
                "ArrayFlashFirmware@0x0",
                "ArrayFlashFirmware@0x1000",
                "ArrayUpdateFirmware->*",
                "ArrayCommitFirmwareUpdate->*",
                "GatewayCommitFirmwareUpdate->*",
                "GatewayFlashFirmware@0x0",
                "GatewayFlashFirmware@0x1000",
                "GatewayUpdateFirmware->1",
                "GatewayCommitFirmwareUpdate->1",
                "GatewayUpdateFirmware->0",
                "GatewayCommitFirmwareUpdate->0",
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_matching_bundle_is_only_committed_without_force() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(running()),
            gateway: section(running()),
        };

        let (result, steps) = run_on_emulator(bundle, false).await;

        result.unwrap();
        assert_eq!(
            steps,
            [
                "ArrayCommitFirmwareUpdate->*",
                "GatewayCommitFirmwareUpdate->*"
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_mismatched_array_is_reset_before_flashing_and_never_committed() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(other()),
            gateway: None,
        };

        let (result, steps) = run_on_emulator(bundle, true).await;

        assert!(
            format!("{:#}", result.unwrap_err()).contains("not confirming"),
            "the emulator keeps reporting its own version"
        );
        assert_eq!(
            steps,
            [
                "GatewayResetArray->0",
                "GatewayResetArray->1",
                "ArrayFlashFirmware@0x0",
                "ArrayFlashFirmware@0x1000",
                "ArrayUpdateFirmware->*",
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_mismatched_gateway_is_rebooted_downstream_first_and_never_committed() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: None,
            gateway: section(other()),
        };

        let (result, steps) = run_on_emulator(bundle, false).await;

        assert!(format!("{:#}", result.unwrap_err()).contains("not confirming"));
        assert_eq!(
            steps,
            [
                "GatewayReboot->1",
                "GatewayReboot->0",
                "GatewayFlashFirmware@0x0",
                "GatewayFlashFirmware@0x1000",
                "GatewayUpdateFirmware->1",
            ]
        );
    }

    #[test]
    fn a_device_reports_one_version_or_mixed() {
        let a = EMULATOR_FIRMWARE_VERSION;
        let b = FirmwareVersion::from(other());
        assert_eq!(folded(&[a, a, a]), a.to_string());
        assert_eq!(folded(&[a, b, a]), "mixed");
    }

    #[test]
    fn a_bundle_has_one_version_or_is_rejected() {
        let mut bundle = FirmwareBundle {
            built_at: String::new(),
            array: section(running()),
            gateway: section(running()),
        };
        assert_eq!(bundle_version(&bundle).unwrap(), EMULATOR_FIRMWARE_VERSION);
        bundle.gateway = section(other());
        assert!(bundle_version(&bundle).is_err());
        bundle.array = None;
        assert_eq!(
            bundle_version(&bundle).unwrap(),
            FirmwareVersion::from(other())
        );
    }
}
