---
title: バージョニング
description: SemVer の適用範囲, パッケージ間の版数, ファームウェアのバージョン, Rust の要求版数
sidebar:
  order: 2
slug: 0.0.x/misc/versioning
---

本 SDK は [Semantic Versioning 2.0.0](https://semver.org/lang/ja/) に従います.
メジャーバージョンが 0 の間は, マイナーバージョンの更新が破壊的変更を含む場合があります.

変更履歴は [CHANGELOG](https://github.com/tixel-co-ltd/tixel-sdk/blob/main/CHANGELOG.md) を参照してください.

## Rust の要求版数

MSRV は保証しません.
本 SDK は常に最新の stable Rust でビルドできることのみを保証します.

## パッケージ間の版数

`tixel-rs` / `tixel-rs-pattern` / `tixel-rs-pattern-holo` / `tixel-rs-modulation` / `tixel-rs-emulator` などのクレートは, 同じ版数でリリースされます.
同時に使うパッケージは版数を揃えてください.
異なる版数のパッケージを混在させた場合の動作は保証しません.

[コンソール](/tixel-sdk/0.0.x/guide/console/) はクレートとは独立に版数を付け, `console-v*` のタグでリリースします.

## ファームウェアのバージョン

ファームウェアは SDK とは独立にバージョンを持ちます.
SDK を更新したときは, ファームウェアも提供されている最新のものへ更新することを推奨します ([ファームウェア](/tixel-sdk/0.0.x/getting-started/setup/firmware/) 参照).
