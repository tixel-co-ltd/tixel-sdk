---
title: Hardware
description: How to connect Tixel Units to the PC
sidebar:
  order: 1
slug: en/0.0.x/getting-started/setup/hardware
---

This page describes how to connect Tixel Units to the PC.
For the structure, dimensions and coordinate system of a Unit, see [Tixel Unit](/tixel-sdk/en/0.0.x/hardware/unit/).

## Ethernet Connection

A Unit has two Ethernet ports, labeled J1/In and J2/Out on the board.
Connect the PC to In of the first Unit with an Ethernet cable.
When using several Units, connect Out of the n-th Unit to In of the (n+1)-th Unit.
Leave Out of the last Unit unconnected.

The Units are numbered 0, 1, 2, ... starting from the one closest to the PC.
When defining a `Geometry` in the SDK, list the Units in this order.

:::caution
Use CAT 5e or better Ethernet cables.
:::

## Power Supply

A Unit is powered by an 18 V DC supply.
For wiring details, see [Tixel Unit](/tixel-sdk/en/0.0.x/hardware/unit/).
