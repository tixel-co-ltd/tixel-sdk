---
title: ハードウェア
description: Tixel Unit と PC の接続手順
sidebar:
  order: 1
slug: 0.0.x/getting-started/setup/hardware
---

ここでは, Tixel Unit と PC を接続する手順を説明します.
Unit の構成・寸法・座標系などの詳細は [Tixel Unit](/tixel-sdk/0.0.x/hardware/unit/) を参照してください.

## Ethernet の接続

Unit には Ethernet ポートが 2 つあり, 基板上の表記は J1/In と J2/Out です.
PC と 1 台目の Unit の In を Ethernet ケーブルで接続します.
複数台を使う場合は, n 台目の Unit の Out と n+1 台目の Unit の In を接続します.
最後の Unit の Out には何も接続しません.

PC に近い Unit から順に 0, 1, 2, ... 番目の Unit になります.
SDK で `Geometry` を定義するときは, この順で Unit を並べます.

:::caution
Ethernet ケーブルは CAT 5e 以上のものを使用してください.
:::

## 電源

Unit の電源は 18 V の直流電源を使用します.
配線の詳細は [Tixel Unit](/tixel-sdk/0.0.x/hardware/unit/) を参照してください.
