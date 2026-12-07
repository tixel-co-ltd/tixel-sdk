---
title: FAQ
description: Frequently asked questions
sidebar:
  order: 1
---

## `open` fails with `UdpError::NoUnitFound`

No Unit responded on any network interface.
Check the following.

- The Units are powered on and connected to the PC with Ethernet cables.
- The host firewall allows inbound UDP from source port 34997 (see [Host Network Setup](/tixel-sdk/en/getting-started/setup/network/)).
  Otherwise only the replies from the Units are dropped.

## `open` fails with `UdpError::NoLinkLocalAddress`

IPv6 is disabled on the specified network interface.
Enable IPv6 (see [Host Network Setup](/tixel-sdk/en/getting-started/setup/network/)).

## `open` fails with `UdpError::AmbiguousInterface`

Units responded on more than one network interface.
Specify the interface to use with `iface` of [`TransportOption`](/tixel-sdk/en/api/basics/transport-option/#interface).

## `open` fails with `UdpError::DeviceCountMismatch`

The number of Units in the `Geometry` does not match the number of Units actually connected.
Check the number of Units in the `Geometry` and the power and Ethernet connections of all Units.

## The ultrasound does not stop when the program exits

This is by design.
Dropping a `Client` sends nothing to the Units, and they keep the last output.
To stop the output, send a silent [`Pattern`](/tixel-sdk/en/api/command/pattern/) before exiting (see [Client](/tixel-sdk/en/api/basics/client/)).
To prepare for host crashes and the like, set up the [failsafe](/tixel-sdk/en/guide/failsafe/).

## The outputs of multiple Units are misaligned

For example when the Units were powered on separately, the playback positions of Modulation and STM drift apart between Units.
Realign them with `Controller::realign` (see [Time Synchronization](/tixel-sdk/en/guide/time-sync/#aligning-the-playback-position)).

## The Silencer setting results in an error

The completion time of the Silencer is longer than the sampling period of the Pattern (STM).
It is reported as `PayloadError::SilencerConstraint` if detected before sending, and as `ErrorKind::InvalidSilencerSetting` if detected by the Unit.
See [Tutorial/Silencer](/tixel-sdk/en/getting-started/tutorial/silencer/) for how to deal with it.
