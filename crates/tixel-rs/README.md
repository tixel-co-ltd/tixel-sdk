# tixel-rs

Async client library for Tixel, a distributed ultrasound phased array built from Tixel Units chained over Ethernet.

This crate drives a Tixel system over UDP: it discovers the devices, builds the wire frames, and exposes an `async` API for sending phase/intensity patterns and amplitude modulation through `Controller::send`.

The crate talks to the devices over the tokio-based UDP transport, or through a user-supplied `Transport`.

## Documentation

* [日本語](https://tixel-co-ltd.github.io/tixel-sdk/)
* [English](https://tixel-co-ltd.github.io/tixel-sdk/en/)

## License

MIT. See [LICENSE](./LICENSE).
