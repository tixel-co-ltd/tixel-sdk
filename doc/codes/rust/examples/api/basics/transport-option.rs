use tixel_rs::{Interface, TransportOption};

fn main() {
    let iface = Interface::Auto;
    let realign_attempts = 3;
    let max_inflight = 4;
    let init_arrays_on_open = true;
    let heartbeat_interval = None;
    // ANCHOR: api
    TransportOption {
        iface,
        realign_attempts,
        max_inflight,
        init_arrays_on_open,
        heartbeat_interval,
    };
    // ANCHOR_END: api

    // ANCHOR: iface
    Interface::Auto;
    Interface::Name("eth0".to_string());
    Interface::Loopback(34997);
    // ANCHOR_END: iface

    // ANCHOR: iface_from
    Interface::from("eth0");
    Interface::from("loopback");
    Interface::from("loopback:40000");
    Interface::from(std::env::args().nth(1).as_deref());
    // ANCHOR_END: iface_from
}
