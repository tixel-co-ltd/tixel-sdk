---
title: Versioning
description: Scope of SemVer, versions across packages, firmware versions, and
  required Rust version
sidebar:
  order: 2
slug: en/0.0.x/misc/versioning
---

This SDK follows [Semantic Versioning 2.0.0](https://semver.org/).
While the major version is 0, a minor version update may contain breaking changes.

See the [CHANGELOG](https://github.com/tixel-co-ltd/tixel-sdk/blob/main/CHANGELOG.md) for the change history.

## Required Rust version

The MSRV is not guaranteed.
This SDK only guarantees that it always builds with the latest stable Rust.

## Versions across packages

Crates such as `tixel-rs` / `tixel-rs-pattern` / `tixel-rs-pattern-holo` / `tixel-rs-modulation` / `tixel-rs-emulator` are released with the same version.
Use the same version for packages used together.
Behavior when mixing packages of different versions is not guaranteed.

The [console](/tixel-sdk/en/0.0.x/guide/console/) is versioned independently of the crates and released with `console-v*` tags.

## Firmware versions

The firmware has its own version, independent of the SDK.
When you update the SDK, it is recommended to also update the firmware to the latest provided one (see [Firmware](/tixel-sdk/en/0.0.x/getting-started/setup/firmware/)).
