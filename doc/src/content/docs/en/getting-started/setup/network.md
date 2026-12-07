---
title: Host Network Setup
description: Firewall and NIC settings for talking to Tixel over UDP
sidebar:
  order: 3
---

The host and Tixel communicate over UDP on IPv6 link-local addresses.
The UDP port on the Unit side is **34997**.

No IP address needs to be configured on the host NIC, and no root / administrator privileges are required.
The NIC the Units are attached to is detected automatically.
The following settings are needed, however.

## Enable IPv6

IPv6 must be enabled on the NIC the Units are attached to.
A NIC with IPv6 disabled gets no link-local address and cannot communicate.

- Windows: make sure "Internet Protocol Version 6 (TCP/IPv6)" is checked in the adapter properties
- Linux: make sure `ip -6 addr show dev <if>` shows an address starting with `fe80::`

## Allow Inbound Traffic in the Firewall

To discover and initialize the Units, the host sends requests to a multicast address, and each Unit replies from its own address.
Because the replies come from a different address than the destination, they may be dropped depending on the firewall settings.
If the replies are dropped, the Units cannot be discovered.
Therefore, allow inbound traffic from UDP source port 34997 on the NIC the Units are attached to.

### Linux

With `ufw`, allow it as follows.

```sh
sudo ufw allow in on <if> proto udp from fe80::/10 port 34997
```

Replace `<if>` with the name of the NIC the Units are attached to (e.g. `enp3s0`).

### Windows

Add an inbound rule to Windows Defender Firewall.

1. Choose **Inbound Rules** → **New Rule** → **Custom**
1. Choose **UDP** as the protocol type and set **Remote port** to `34997`
1. Choose **Allow the connection** and apply it to the network profile of the NIC the Units are attached to

From PowerShell (as administrator), the rule can be added as follows.

```powershell
New-NetFirewallRule -DisplayName "Tixel" -Direction Inbound -Protocol UDP -RemotePort 34997 -Action Allow
```

### macOS

If the application firewall is enabled, allow incoming connections for the application that uses Tixel.

## Selecting the NIC

By default, the SDK queries every NIC that has a link-local address and uses the one on which a Unit responds.
If Units respond on more than one NIC, an error is returned, so specify the NIC name with `iface` of [`TransportOption`](/tixel-sdk/en/api/basics/transport-option/).

```rust
let option = TransportOption {
    iface: Interface::Name("enp3s0".into()),
    ..Default::default()
};
```

## Disable Interrupt Moderation

Interrupt moderation (interrupt coalescing) on the NIC increases receive latency and makes it fluctuate.
For applications that need low latency, it is recommended to turn it off.

- Linux: `sudo ethtool -C <if> rx-usecs 0`
- Windows: open the adapter properties in Device Manager and set "Interrupt Moderation" under **Advanced** to "Disabled"
