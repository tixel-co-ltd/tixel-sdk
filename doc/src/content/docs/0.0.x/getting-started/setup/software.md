---
title: ソフトウェア
description: SDK を構成するパッケージとツールの一覧
sidebar:
  order: 4
slug: 0.0.x/getting-started/setup/software
---

Tixel SDK は Rust で実装されており, Windows / macOS / Linux で動作します.
提供されるパッケージは以下の通りです.

* [tixel-rs](https://crates.io/crates/tixel-rs): クライアント本体
* [tixel-rs-core](https://crates.io/crates/tixel-rs-core): 基盤層
* [tixel-rs-pattern](https://crates.io/crates/tixel-rs-pattern): パターン計算 (単一焦点等)
* [tixel-rs-pattern-holo](https://crates.io/crates/tixel-rs-pattern-holo): 多焦点最適化
* [tixel-rs-modulation](https://crates.io/crates/tixel-rs-modulation): AM 変調計算
* [tixel-rs-emulator](https://crates.io/crates/tixel-rs-emulator): 実機なしで送信内容を記録し, 音場を計算するエミュレータ
* [tixel-rs-firmware-emulator](https://crates.io/crates/tixel-rs-firmware-emulator): ファームウェアのエミュレータ
* [tixel-protocol](https://crates.io/crates/tixel-protocol): 通信プロトコルの定義

使い方は [チュートリアル](/tixel-sdk/0.0.x/getting-started/tutorial/single-unit/) を参照してください.

## ツール

GUI の tixel-console から, 音場シミュレータ (`tixel-simulator`) とファームウェアアップデータ (`tixel-firmware-updater`) を使えます.
インストール方法は [ファームウェア](/tixel-sdk/0.0.x/getting-started/setup/firmware/#事前準備) を参照してください.
