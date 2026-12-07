---
title: Software
description: The packages and tools that make up the SDK
sidebar:
  order: 4
---

The Tixel SDK is implemented in Rust and runs on Windows, macOS and Linux.
The following packages are provided.

- [tixel-rs](https://crates.io/crates/tixel-rs): the client itself
- [tixel-rs-core](https://crates.io/crates/tixel-rs-core): the foundation layer
- [tixel-rs-pattern](https://crates.io/crates/tixel-rs-pattern): pattern computation (single focus, etc.)
- [tixel-rs-pattern-holo](https://crates.io/crates/tixel-rs-pattern-holo): multi-focus optimization
- [tixel-rs-modulation](https://crates.io/crates/tixel-rs-modulation): AM modulation computation
- [tixel-rs-emulator](https://crates.io/crates/tixel-rs-emulator): an emulator that records what is sent without hardware and computes the sound field
- [tixel-rs-firmware-emulator](https://crates.io/crates/tixel-rs-firmware-emulator): a firmware emulator
- [tixel-protocol](https://crates.io/crates/tixel-protocol): the communication protocol definitions

Usually it is enough to add `tixel-rs` and, as needed, `tixel-rs-pattern` / `tixel-rs-pattern-holo` / `tixel-rs-modulation` as dependencies.
`tixel-rs` runs on the `tokio` runtime.

```sh
cargo add tixel-rs tixel-rs-pattern tixel-rs-modulation
cargo add tokio --features full
```

See the [Tutorial](/tixel-sdk/en/getting-started/tutorial/single-unit/) for usage.

## Tools

The GUI tixel-console gives access to the sound field simulator (`tixel-simulator`) and the firmware updater (`tixel-firmware-updater`).
See [Firmware](/tixel-sdk/en/getting-started/setup/firmware/#preparation) for how to install it.
