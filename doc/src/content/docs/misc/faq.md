---
title: FAQ
description: よくある質問
sidebar:
  order: 1
---

## `open` が `UdpError::NoUnitFound` で失敗する

Unit がどのネットワークインタフェースからも応答しなかった.
以下を確認すること.

- Unit の電源が入っていて, PC と Ethernet ケーブルで接続されているか.
- ホストのファイアウォールが, 送信元 UDP ポート 34997 からの受信を許可しているか ([ホストのネットワーク設定](/tixel-sdk/getting-started/setup/network/) 参照).
  許可されていないと, Unit からの返信だけが弾かれる.

## `open` が `UdpError::NoLinkLocalAddress` で失敗する

指定したネットワークインタフェースで IPv6 が無効になっている.
IPv6 を有効にすること ([ホストのネットワーク設定](/tixel-sdk/getting-started/setup/network/) 参照).

## `open` が `UdpError::AmbiguousInterface` で失敗する

複数のネットワークインタフェースから Unit が応答した.
[`TransportOption`](/tixel-sdk/api/basics/transport-option/#interface) の `iface` で使うインタフェースを指定すること.

## `open` が `UdpError::DeviceCountMismatch` で失敗する

`Geometry` に指定した Unit の台数と, 実際に接続されている Unit の台数が一致しない.
`Geometry` の台数と, 全 Unit の電源・Ethernet ケーブルの接続を確認すること.

## プログラムを終了しても超音波が止まらない

仕様である.
`Client` を drop しても Unit へは何も送らず, Unit は直前の出力を続ける.
出力を止めるには, 終了前に無音の [`Pattern`](/tixel-sdk/api/command/pattern/) を送ること ([Client](/tixel-sdk/api/basics/client/) 参照).
ホストのクラッシュなどに備える場合は, [フェイルセーフ](/tixel-sdk/guide/failsafe/) を設定する.

## 複数の Unit の出力がずれている

Unit の電源を別々に入れた場合などには, Unit 間で Modulation や STM の再生位置がずれる.
`Controller::realign` で揃え直すこと ([時刻同期](/tixel-sdk/guide/time-sync/#再生位置の整列) 参照).

## Silencer の設定でエラーになる

Silencer の補間完了時間が, Pattern (STM) のサンプリング周期より長い.
送信前に検出されれば `PayloadError::SilencerConstraint`, Unit が検出すれば `ErrorKind::InvalidSilencerSetting` になる.
対処方法は [チュートリアル/静音化](/tixel-sdk/getting-started/tutorial/silencer/) を参照すること.
