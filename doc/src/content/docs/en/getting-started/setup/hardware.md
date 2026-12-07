---
title: Hardware
description: How to connect Tixel Units to the PC
sidebar:
  order: 1
---

This page describes how to connect Tixel Units to the PC.
For the structure, dimensions and coordinate system of a Unit, see [Tixel Unit](/tixel-sdk/en/hardware/unit/).

## Ethernet Connection

A Unit has two Ethernet ports, labeled J1 (upstream) and J2 (downstream) on the board.
Connect the PC to J1 of the first Unit with an Ethernet cable.
When using several Units, connect J2 of the n-th Unit to J1 of the (n+1)-th Unit.
Leave J2 of the last Unit unconnected.

The Units are numbered 0, 1, 2, ... starting from the one closest to the PC.
When defining a `Geometry` in the SDK, list the Units in this order.

:::caution
Use CAT 5e or better Ethernet cables.
:::

## Power Supply

A Unit is powered by an 18 V DC supply.
For wiring details, see [Tixel Unit](/tixel-sdk/en/hardware/unit/).

When using several Units, it is recommended to power them on at the same time.
If they are powered on separately, their output has to be realigned with `realign` as described in [Multiple Units](/tixel-sdk/en/getting-started/tutorial/multiple-unit/#synchronization-between-units).
