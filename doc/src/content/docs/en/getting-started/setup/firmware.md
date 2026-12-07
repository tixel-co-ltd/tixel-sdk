---
title: Firmware
description: Updating the Gateway / Array Module firmware with tixel-console
sidebar:
  order: 2
---

For a Tixel Unit to work correctly, it must run firmware of a version supported by the SDK.
A Unit has two kinds of firmware, Gateway and Array Module, and both are updated from a firmware bundle (`.txlfw` file) that contains them together.
The update runs over Ethernet, so no programmer is needed.

:::caution
If the firmware version does not match the SDK, correct operation is not guaranteed.
:::

## Preparation

Complete the [Host Network Setup](/tixel-sdk/en/getting-started/setup/network/) first.

The firmware is updated with the **Firmware** tab of the GUI console tixel-console.
To install tixel-console, open the newest `console-v*` entry on the [releases page](https://github.com/tixel-co-ltd/tixel-sdk/releases) and run the install command shown there.
The command-line firmware updater `tixel-firmware-updater` is installed along with it.

## Steps

1. Connect the Units to the PC with Ethernet cables and power them on
1. Start tixel-console and open the **Firmware** tab
1. Set **Bundle** to the `.txlfw` file (you can pick it with **Browse...**)
1. Enter the number of connected Units in **Units**
1. If needed, enter the name of the NIC the Units are attached to in **Interface** (detected automatically when left empty)
1. Press **Update**. The current version of each Unit and the version in the bundle are shown; check them and press **Update**
1. Progress is shown in the log at the bottom of the panel. The Array Modules are updated first, then the Gateways
1. When it finishes, power-cycle all Units at the same time

Firmware that already matches the bundle version is not written.
To write it anyway, check **Force**.

**Do not turn off the power during the update**.
If it fails, power-cycle the Units and retry with **Force** checked.

## Updating from the Command Line

The same update can be done with `tixel-firmware-updater`.

```sh
tixel-firmware-updater <bundle.txlfw> --units <N>
```

| Option | Description |
|--------|-------------|
| `--units <N>` | Number of connected Units (default: 1) |
| `--interface <IF>` | Name of the NIC the Units are attached to. Detected automatically when omitted |
| `--force` | Write even if the version already matches |
| `--check` | Only print the bundle version and the current version of each Unit; write nothing |

See [Firmware Update](/tixel-sdk/en/guide/firmware-update/) for details.
