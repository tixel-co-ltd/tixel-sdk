# tixel-rs-recipes

Rust recipes that do not fit in the documentation. Each recipe is a standalone crate under `recipes/<name>/`.

## `nucleo-f439zi-embassy`

Runs `Controller` on a NUCLEO-F439ZI with embassy-net.

`EmbassyNetTransport` implements `Transport` over an embassy-net `UdpSocket` on a static link-local address derived from the chip UID.
It opens `NUM_UNITS` Units on the on-board Ethernet (`ArrayInit` and `Clear` run inside `open_with`) and prints their firmware versions over defmt RTT.
A separate task then checks the health of every device each second, while the main loop moves a full-intensity focus around a 30 mm radius circle 150 mm above the geometry center in 100 steps, sending a `Pattern` and then waiting 10 ms at each step.

Connect the board directly (or through a switch) to the Unit. Discover goes to `ff02::1`, and the Units reply by unicast to the board's link-local address.

```sh
cd recipes/nucleo-f439zi-embassy
cargo run --release
```

([`probe-rs`](https://probe.rs/) is required.)
