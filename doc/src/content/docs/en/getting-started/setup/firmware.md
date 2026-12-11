---
title: Firmware
description: Updating the firmware with tixel-console
sidebar:
  order: 3
---

For a Tixel Unit to work correctly, it must run firmware of a version supported by the SDK.

:::caution
If the firmware version does not match the SDK, correct operation is not guaranteed.
:::

## Preparation

Complete the [Host Network Setup](/tixel-sdk/en/getting-started/setup/network/) first.

The firmware is updated with the **Firmware** tab of the GUI console tixel-console.
To install tixel-console, open the newest `console-v*` entry on the [releases page](https://github.com/tixel-co-ltd/tixel-sdk/releases) and run the install command shown there.
tixel-console downloads the firmware from the `firmware-v*` entries on the same [releases page](https://github.com/tixel-co-ltd/tixel-sdk/releases) automatically.
The download requires an internet connection.

## Steps

1. Connect the devices to the PC with Ethernet cables and power them on
1. Start tixel-console and open the **Firmware** tab
1. Select the version that matches the SDK you use in **Version**
1. Enter the number of connected devices in **Devices**
1. If needed, enter the name of the NIC the devices are attached to in **Interface** (detected automatically when left empty)
1. Press **Update**. The firmware is downloaded, and the current version of each device and the version to be written are shown; check them and press **Update**
1. Progress is shown in the log at the bottom of the panel
1. When it finishes, power-cycle all devices at the same time

**Do not turn off the power during the update**.
If it fails, power-cycle the devices and retry with **Force** checked.
