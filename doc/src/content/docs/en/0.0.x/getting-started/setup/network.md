---
title: Host Network Setup
description: Firewall and NIC settings for talking to Tixel over UDP
sidebar:
  order: 2
slug: en/0.0.x/getting-started/setup/network
---

The host and Tixel communicate over UDP on IPv6 link-local addresses.
The UDP port on the Unit side is **34997**.

The following settings are needed to use the Tixel SDK.

## Enable IPv6

IPv6 must be enabled on the NIC the Units are attached to.

* Windows: make sure "Internet Protocol Version 6 (TCP/IPv6)" is checked in the adapter properties
* Linux: make sure `ip -6 addr show dev <if>` shows an address starting with `fe80::`

## Allow Inbound Traffic in the Firewall

Allow inbound traffic from UDP source port 34997 on the NIC the Units are attached to.

### Linux

With `ufw`, allow it as follows.

```sh
sudo ufw allow in on <if> proto udp from fe80::/10 port 34997
```

Replace `<if>` with the name of the NIC the Units are attached to (e.g. `enp3s0`).

### Windows

Add an inbound rule to Windows Defender Firewall.

1. Choose **Inbound Rules** → **New Rule** → **Custom**
2. Choose **UDP** as the protocol type and set **Remote port** to `34997`
3. Choose **Allow the connection** and apply it to the network profile of the NIC the Units are attached to

From PowerShell (as administrator), the rule can be added as follows.

```powershell
New-NetFirewallRule -DisplayName "Tixel" -Direction Inbound -Protocol UDP -RemotePort 34997 -Action Allow
```

### macOS

If the application firewall is enabled, allow incoming connections for the application that uses Tixel.

## Disable Interrupt Moderation (Recommended)

For applications that need low latency, it is recommended to turn off interrupt moderation (interrupt coalescing) on the NIC.

* Linux: `sudo ethtool -C <if> rx-usecs 0`
* Windows: open the adapter properties in Device Manager and set "Interrupt Moderation" under **Advanced** to "Disabled"
