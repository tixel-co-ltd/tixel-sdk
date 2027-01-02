use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    /// Network interface name (e.g. enp7s0). Autodetected when omitted.
    #[arg(long, default_value = None)]
    pub interface: Option<String>,

    /// Number of devices
    #[arg(long, default_value_t = 1)]
    pub devices: usize,
}
