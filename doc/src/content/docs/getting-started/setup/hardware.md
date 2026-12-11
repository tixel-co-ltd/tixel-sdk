---
title: ハードウェア
description: Tixel Unit と PC の接続手順
sidebar:
  order: 1
---

ここでは, Tixel Unit と PC を接続する手順を説明します.
デバイスの構成・寸法・座標系などの詳細は [Tixel Unit](/tixel-sdk/hardware/device/) を参照してください.

## Ethernet の接続

デバイスには Ethernet ポートが 2 つあり, 基板上の表記は J1/In と J2/Out です.
PC と 1 台目のデバイスの In を Ethernet ケーブルで接続します.
複数台を使う場合は, n 台目のデバイスの Out と n+1 台目のデバイスの In を接続します.
最後のデバイスの Out には何も接続しません.

PC に近いデバイスから順に 0, 1, 2, ... 番目のデバイスになります.
SDK で `Geometry` を定義するときは, この順でデバイスを並べます.

:::caution
Ethernet ケーブルは CAT 5e 以上のものを使用してください.
:::

## 電源

デバイスの電源は 18 V の直流電源を使用します.
配線の詳細は [Tixel Unit](/tixel-sdk/hardware/device/) を参照してください.

