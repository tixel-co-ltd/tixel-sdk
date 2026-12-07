# tixel-rs

Async client library for Tixel, a distributed ultrasound phased array made of a Gateway and the Array Modules chained behind it.

This crate drives a Tixel system over UDP: it discovers and enumerates the Gateways, builds the wire frames, and exposes an `async` API for sending phase/intensity patterns and amplitude modulation through `Controller::send`.

The default `std` feature provides the tokio-based UDP transport. Without it, the crate builds for `no_std` targets and talks to the devices through a user-supplied `Transport`.

## Documentation

* [日本語](https://tixel-co-ltd.github.io/tixel-sdk/)
* [English](https://tixel-co-ltd.github.io/tixel-sdk/en/)

## License

MIT. See [LICENSE](./LICENSE).
