# tixel-simulator

Sound-field simulator for Tixel (`tixel-simulator`), a native window (eframe + wgpu).

## How to use

The simulator emulates Tixel Units over UDP on the host (IPv6 loopback): it answers the enumeration on
**`[::1]:34997`** (change it with `--port`), runs the emulated Gateway and Array Modules on the frames a client sends and draws the sound field in its window.

Open a client with the interface `loopback` (`loopback:<port>` for another port):

```rust
let option = TransportOption {
    iface: Interface::from("loopback"),
    ..Default::default()
};
let client = Controller::open(&geometry, &option).await?;
```

The number and placement of the emulated Units are set only in the **Geometry** tab; the client does not send them.
Make them match the client's geometry before opening it.
Add (appended one Unit width along the last Unit's +x), remove and reorder the Units, and enter each origin (mm) and orientation (ZYZ Euler angles, degrees).
Unit n in the tab is the n-th Unit of the chain (`geometry[n]` of the client).
"Save to file" writes the geometry as JSON (an array of `{ "origin": [x, y, z], "rotation": [w, x, y, z] }`) and "Load from file" loads such a file.
Changing the number of Units rebuilds the emulated Units (reopen the client); changing only the placement, orientation or order keeps their state.
The display settings (Slice / Camera / Environment / Settings tabs) are kept across restarts.

## Running

```bash
# in tixel-sdk/
cargo xtask simulator run                 # Units on [::1]:34997
cargo xtask simulator run --port 50000    # Units on [::1]:50000
```
