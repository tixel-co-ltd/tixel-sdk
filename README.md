<h1 align="center">
Tixel SDK
</h1>

<p align="center">
Tixel is an ultrasound phased array system for midair haptics.
This repository contains the client libraries and tools to drive Tixel devices.
This cross-platform SDK supports Windows, macOS, and Linux.
</p>

## Documents

* [日本語/Japanese](https://tixel-co-ltd.github.io/tixel-sdk/)
* [English](https://tixel-co-ltd.github.io/tixel-sdk/en/)

## Structure

This repository is a monorepo. See the README in each subfolder for details.

- Software libraries
  - [`crates/`](./crates): Rust client library [![tixel-rs](https://img.shields.io/crates/v/tixel-rs?label=tixel-rs)](https://crates.io/crates/tixel-rs)
- Applications
  - [`tools/`](./tools): Auxiliary CLI tools
- [`examples/`](./examples): Minimal code samples in Rust
- [`doc/`](./doc): Documentation site sources

## License

This SDK is licensed under the [MIT license](./LICENSE).

## Author

Shun Suzuki, 2026
