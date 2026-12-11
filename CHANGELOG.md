# Changelog

## [0.0.2] - 2026-12-11

### 💥 Breaking Changes

- [**breaking**] Wait for PTP lock on open and send realign as the Synchronize command
- [**breaking**] Replace TransportOption::max_inflight with send_buffer_bytes and fix the in-flight window to the firmware's
- *(tixel-rs)* [**breaking**] Release failsafe at the end of open and reset arrays per unit
- *(tixel-rs-pattern)* [**breaking**] Project Bessel beams onto any direction and bound beam orders
- *(tixel-protocol)* [**breaking**] Drop is_mod_divider_valid and share the chunked write header with firmware writes
- [**breaking**] Report firmware version and health per device and drop the per-MCU controller methods
- [**breaking**] Describe the hardware in devices and hide the MCU split from the public API

### 🚀 Features

- *(console)* Download the firmware bundle from GitHub releases instead of picking a local file
- *(protocol)* Add BOOT_ERROR_INVALID_IMAGE for a bootloader that rejects the ACTIVE image
- Read the serial number and bootloader version of each device

### 🐛 Bug Fixes

- *(tixel-rs)* Keep rounds consistent across msg id wraps, dropped sends and exclusive commands
- *(tixel-rs-firmware-emulator)* Start modulation banks at full scale and require exact foci writes
- *(console)* Rewrite every device of a part once any of them differs from the bundle

### 📦 Dependencies

- *(deps)* Bump serde to 1.0.230

## [0.0.1] - 2026-12-10


