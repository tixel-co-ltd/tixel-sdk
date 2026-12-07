---
title: ファームウェア
description: tixel-console を用いた Gateway / Array Module ファームウェアの更新手順
sidebar:
  order: 2
---

Tixel Unit を正しく動作させるには, SDK に対応したバージョンのファームウェアが書き込まれている必要がある.
Unit には Gateway と Array Module の 2 種類のファームウェアがあり, 両方をまとめたファームウェアバンドル (`.txlfw` ファイル) で更新する.
更新は Ethernet 経由で行うので, 書き込み器などは要らない.

:::caution
ファームウェアのバージョンが SDK と一致しない場合, 正常な動作は保証されない.
:::

## 事前準備

[ホストのネットワーク設定](/tixel-sdk/getting-started/setup/network/) を済ませておくこと.

ファームウェアの更新には, GUI コンソール tixel-console の **Firmware** タブを使う.
tixel-console は, [リリースページ](https://github.com/tixel-co-ltd/tixel-sdk/releases) の最新の `console-v*` を開き, 記載されているインストールコマンドを実行してインストールする.
コマンドラインのファームウェアアップデータ `tixel-firmware-updater` も同時にインストールされる.

## 手順

1. Unit と PC を Ethernet ケーブルで接続し, 電源を入れる
1. tixel-console を起動し, **Firmware** タブを開く
1. **Bundle** に `.txlfw` ファイルを指定する (**Browse...** から選択できる)
1. **Units** に接続している Unit の台数を入れる
1. 必要なら **Interface** に Unit を接続した NIC の名前を入れる (空欄なら自動で検出する)
1. **Update** を押す. 各 Unit の現在のバージョンとバンドルのバージョンが表示されるので, 確認して **Update** を押す
1. 進捗はパネル下部のログに表示される. Array Module, Gateway の順に更新される
1. 処理が終わったら, 全 Unit の電源を同時に入れ直す

既にバンドルと同じバージョンのファームウェアは書き込まれない.
同じバージョンでも書き込みたい場合は **Force** にチェックを入れる.

**更新中に電源を切らないこと**.
失敗した場合は, 電源を再投入してから **Force** にチェックを入れてやり直すこと.

## コマンドラインからの更新

tixel-console と同じ処理は `tixel-firmware-updater` からも行える.

```sh
tixel-firmware-updater <bundle.txlfw> --units <N>
```

| オプション | 説明 |
|-----------|------|
| `--units <N>` | 接続している Unit の台数 (既定: 1) |
| `--interface <IF>` | Unit を接続した NIC の名前. 省略時は自動で検出する |
| `--force` | バージョンが一致していても書き込む |
| `--check` | バンドルと各 Unit の現在のバージョンを表示するだけで, 書き込まない |

更新の詳細は [ファームウェアの更新](/tixel-sdk/guide/firmware-update/) を参照.
