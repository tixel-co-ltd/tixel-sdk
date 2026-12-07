---
title: ソフトウェア
description: SDK を構成するパッケージとツールの一覧
sidebar:
  order: 4
---

Tixel SDK は Rust で実装されており, Windows / macOS / Linux で動作する.
提供されるパッケージは以下の通り.

- [tixel-rs](https://crates.io/crates/tixel-rs): クライアント本体
- [tixel-rs-core](https://crates.io/crates/tixel-rs-core): 基盤層
- [tixel-rs-pattern](https://crates.io/crates/tixel-rs-pattern): パターン計算 (単一焦点等)
- [tixel-rs-pattern-holo](https://crates.io/crates/tixel-rs-pattern-holo): 多焦点最適化
- [tixel-rs-modulation](https://crates.io/crates/tixel-rs-modulation): AM 変調計算
- [tixel-rs-emulator](https://crates.io/crates/tixel-rs-emulator): 実機なしで送信内容を記録し, 音場を計算するエミュレータ
- [tixel-rs-firmware-emulator](https://crates.io/crates/tixel-rs-firmware-emulator): ファームウェアのエミュレータ
- [tixel-protocol](https://crates.io/crates/tixel-protocol): 通信プロトコルの定義

通常は `tixel-rs` と, 必要に応じて `tixel-rs-pattern` / `tixel-rs-pattern-holo` / `tixel-rs-modulation` を依存に追加すればよい.
`tixel-rs` は `tokio` ランタイム上で動作する.

```sh
cargo add tixel-rs tixel-rs-pattern tixel-rs-modulation
cargo add tokio --features full
```

使い方は [チュートリアル](/tixel-sdk/getting-started/tutorial/single-unit/) を参照.

## ツール

GUI の tixel-console から, 音場シミュレータ (`tixel-simulator`) とファームウェアアップデータ (`tixel-firmware-updater`) を使える.
インストール方法は [ファームウェア](/tixel-sdk/getting-started/setup/firmware/#事前準備) を参照.
