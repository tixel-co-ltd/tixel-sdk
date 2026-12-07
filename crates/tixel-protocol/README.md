# tixel-protocol

Wire protocol definitions for Tixel: command tags, error codes, the Tixel frame header, command payloads, protocol constants, and value types.

The client library [`tixel-rs`](https://crates.io/crates/tixel-rs) and the Gateway / Array firmware share this crate, so every type that appears on the wire is defined here exactly once. It is `no_std` and does not allocate.

Application code does not need to depend on it directly; `tixel-rs` re-exports what it needs.

## Documentation

* [日本語](https://tixel-co-ltd.github.io/tixel-sdk/)
* [English](https://tixel-co-ltd.github.io/tixel-sdk/en/)

## License

MIT. See [LICENSE](./LICENSE).
