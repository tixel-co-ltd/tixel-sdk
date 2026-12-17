---
title: FAQ
description: Frequently asked questions
sidebar:
  order: 1
---

## `open` fails with `NetworkError::NoDeviceFound`

No device responded on any network interface.
Check the following.

- The devices are powered on and connected to the PC with Ethernet cables.
- The host firewall allows inbound UDP from source port 34997 (see [Host Network Setup](/tixel-sdk/en/getting-started/setup/network/)).

## `open` fails with `NetworkError::NoLinkLocalAddress`

IPv6 is disabled on the specified network interface.
Enable IPv6 (see [Host Network Setup](/tixel-sdk/en/getting-started/setup/network/)).

## `open` fails with `NetworkError::AmbiguousInterface`

Devices responded on more than one network interface.
Specify the interface to use with `iface` of [`TransportOption`](/tixel-sdk/en/api/basics/transport-option/#interface).

## `open` fails with `NetworkError::DeviceCountMismatch`

The number of devices in the `Geometry` does not match the number of devices actually connected.
Check the number of devices in the `Geometry` and the power and Ethernet connections of all devices.

## The ultrasound does not stop when the program exits

This is by design.
The devices keep the last output after the program exits.
To stop the output, send a silent [`Pattern`](/tixel-sdk/en/api/command/pattern/) before exiting.
To prepare for host crashes and the like, set up the [failsafe](/tixel-sdk/en/guide/failsafe/).

## The outputs of multiple devices are misaligned

For example when the devices were powered on separately, the playback positions of Modulation and STM drift apart between devices.
Send `Synchronize` to align them again (see [Multiple Devices](/tixel-sdk/en/getting-started/tutorial/multiple-devices/#synchronization-between-devices)).

## The Silencer setting results in an error

The completion time of the Silencer is longer than the sampling period of the Pattern (STM).
It is reported as `PayloadError::SilencerConstraint` or `ErrorKind::InvalidSilencerSetting`.
See [Tutorial/Silencer](/tixel-sdk/en/getting-started/tutorial/silencer/) for how to deal with it.
