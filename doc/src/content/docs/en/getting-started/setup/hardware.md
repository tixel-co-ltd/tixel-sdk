---
title: Hardware
description: How to connect Tixel Units to the PC
sidebar:
  order: 1
---

This page describes how to connect Tixel Units to the PC.
For the structure, dimensions and coordinate system of a device, see [Tixel Unit](/tixel-sdk/en/hardware/device/).

## Ethernet Connection

A device has two Ethernet ports, labeled J1/In and J2/Out on the board.
Connect the PC to In of the first device with an Ethernet cable.
When using several devices, connect Out of the n-th device to In of the (n+1)-th device.
Leave Out of the last device unconnected.

The devices are numbered 0, 1, 2, ... starting from the one closest to the PC.
When defining a `Geometry` in the SDK, list the devices in this order.

:::caution
Use CAT 5e or better Ethernet cables.
:::

## Power Supply

A device is powered by an 18 V DC supply.
For wiring details, see [Tixel Unit](/tixel-sdk/en/hardware/device/).
