# tixel Python bindings

Python bindings for the tixel-rs SDK built with PyO3 and maturin.

| wheel | import | wraps | license |
|-------|--------|-------|---------|
| `tixel-core` | `tixel_core` | `tixel-rs-core` (geometry, value types, error) | MIT |
| `tixel` | `tixel` | `tixel-rs` (client, UDP transport option, datagram builder, STM, commands) | MIT |
| `tixel-pattern` | `tixel_pattern` | `tixel-rs-pattern` (focus, plane, bessel, laguerre_gaussian_phase, ...) | MIT |
| `tixel-pattern-holo` | `tixel_pattern_holo` | `tixel-rs-pattern-holo` (naive, gs, gspat, greedy) | MIT |
| `tixel-modulation` | `tixel_modulation` | `tixel-rs-modulation` (sine, square, fourier, ...) | MIT |
| `tixel-emulator` | `tixel_emulator` | `tixel-rs-emulator` (in-process record, rms, instant) and the UDP firmware emulator | MIT |

`tixel-python-capsule` is an internal rlib holding the cross-wheel `PyCapsule` contracts,
and `tixel-python-cell` is the shared buffer cell behind the pattern and modulation buffers.

## Build

```bash
cargo xtask py build [--debug] [--license]  # build wheels (release default)
cargo xtask py develop [--release]          # editable-install into .venv
cargo xtask py lint                         # clippy over the binding workspace + mypy over tests/
cargo xtask py format [--fix]               # rustfmt
cargo xtask py test                         # develop + pytest
```

[uv](https://docs.astral.sh/uv/) is required.
