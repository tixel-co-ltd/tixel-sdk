---
title: ハードウェア
description: Tixel Unit と PC の接続手順
sidebar:
  order: 1
---

ここでは, Tixel Unit と PC を接続する手順を説明する.
Unit の構成・寸法・座標系などの詳細は [Tixel Unit](/tixel-sdk/hardware/unit/) を参照すること.

## Ethernet の接続

Unit には Ethernet ポートが 2 つあり, 基板上の表記は J1 (上流側) と J2 (下流側) である.
PC と 1 台目の Unit の J1 を Ethernet ケーブルで接続する.
複数台を使う場合は, n 台目の Unit の J2 と n+1 台目の Unit の J1 を接続する.
最後の Unit の J2 には何も接続しない.

PC に近い Unit から順に 0, 1, 2, ... 番目の Unit になる.
SDK で `Geometry` を定義するときは, この順で Unit を並べる.

:::caution
Ethernet ケーブルは CAT 5e 以上のものを使用すること.
:::

## 電源

Unit の電源は 18 V の直流電源を使用する.
配線の詳細は [Tixel Unit](/tixel-sdk/hardware/unit/) を参照すること.

複数台を使う場合は, 全 Unit の電源を同時に入れることを推奨する.
電源を別々に入れた場合は, [複数 Unit](/tixel-sdk/getting-started/tutorial/multiple-unit/#unit-間の同期) で説明する `realign` で Unit 間の出力を揃え直す必要がある.
