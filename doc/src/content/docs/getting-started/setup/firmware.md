---
title: ファームウェア
description: tixel-console を用いたファームウェアの更新手順
sidebar:
  order: 3
---

Tixel Unit を正しく動作させるには, SDK に対応したバージョンのファームウェアが書き込まれている必要があります.

:::caution
ファームウェアのバージョンが SDK と一致しない場合, 正常な動作は保証されません.
:::

## 事前準備

[ホストのネットワーク設定](/tixel-sdk/getting-started/setup/network/) を済ませておいてください.

ファームウェアの更新には, GUI コンソール tixel-console の **Firmware** タブを使います.
tixel-console は, [リリースページ](https://github.com/tixel-co-ltd/tixel-sdk/releases) の最新の `console-v*` を開き, 記載されているインストールコマンドを実行してインストールします.
ファームウェアは, 同じ [リリースページ](https://github.com/tixel-co-ltd/tixel-sdk/releases) の `firmware-v*` から tixel-console が自動でダウンロードします.
ダウンロードにはインターネット接続が必要です.

## 手順

1. デバイスと PC を Ethernet ケーブルで接続し, 電源を入れる
1. tixel-console を起動し, **Firmware** タブを開く
1. **Version** で使用している SDK と同じバージョンを選ぶ
1. **Devices** に接続しているデバイスの台数を入れる
1. 必要なら **Interface** にデバイスを接続した NIC の名前を入れる (空欄なら自動で検出する)
1. **Update** を押します. ファームウェアがダウンロードされ, 各デバイスの現在のバージョンと書き込むバージョンが表示されるので, 確認して **Update** を押す
1. 進捗はパネル下部のログに表示される
1. 処理が終わったら, 全デバイスの電源を同時に入れ直す

**更新中に電源を切らないこと**.
失敗した場合は, 電源を再投入してから **Force** にチェックを入れてやり直してください.

