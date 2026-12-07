---
title: バージョニング
description: SemVer の適用範囲, パッケージ間の版数, ファームウェアのバージョン, Rust の要求版数
sidebar:
  order: 2
---

本 SDK は [Semantic Versioning 2.0.0](https://semver.org/lang/ja/) に従う.
メジャーバージョンが 0 の間は, マイナーバージョンの更新が破壊的変更を含みうる.

変更履歴は [CHANGELOG](https://github.com/tixel-co-ltd/tixel-sdk/blob/main/CHANGELOG.md) を参照すること.

## Rust の要求版数

MSRV は保証しない.
本 SDK は常に最新の stable Rust でビルドできることのみを保証する.

## パッケージ間の版数

`tixel-rs` / `tixel-rs-pattern` / `tixel-rs-pattern-holo` / `tixel-rs-modulation` / `tixel-rs-emulator` などのクレートは, 同じ版数でリリースされる.
同時に使うパッケージは版数を揃えること.
異なる版数のパッケージを混在させた場合の動作は保証しない.

[コンソール](/tixel-sdk/guide/console/) はクレートとは独立に版数を付け, `console-v*` のタグでリリースする.

## ファームウェアのバージョン

Gateway と Array Module のファームウェアは, SDK とは独立にバージョンを持つ.
現在のバージョンは [状態の確認](/tixel-sdk/guide/diagnostics/#ファームウェアバージョン) または `tixel-firmware-updater --check` で確認できる.
SDK を更新したときは, ファームウェアも提供されている最新のものへ更新することを推奨する ([ファームウェア更新](/tixel-sdk/guide/firmware-update/) 参照).
