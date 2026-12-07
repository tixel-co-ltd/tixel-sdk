# tixel-rs-firmware-emulator

Software model of the Tixel Gateway and Array Modules, so the client and tests can exercise the wire protocol and the emission pipeline without hardware.

`EmulatorTransport` plugs the model directly into [`tixel-rs`](https://crates.io/crates/tixel-rs). The `udp` feature provides `UdpEmulator`, a UDP device emulator that `tixel-rs` can connect to over a socket. Also used by [`tixel-rs-emulator`](https://crates.io/crates/tixel-rs-emulator).

## Documentation

* [日本語](https://tixel-co-ltd.github.io/tixel-sdk/)
* [English](https://tixel-co-ltd.github.io/tixel-sdk/en/)

## License

MIT. See [LICENSE](./LICENSE).
