---
title: FAQ
description: よくある質問
sidebar:
  order: 1
slug: 0.0.x/misc/faq
---

## `open` が `UdpError::NoUnitFound` で失敗する

Unit がどのネットワークインタフェースからも応答しませんでした.
以下を確認してください.

* Unit の電源が入っていて, PC と Ethernet ケーブルで接続されているか.
* ホストのファイアウォールが, 送信元 UDP ポート 34997 からの受信を許可しているか ([ホストのネットワーク設定](/tixel-sdk/0.0.x/getting-started/setup/network/) 参照).

## `open` が `UdpError::NoLinkLocalAddress` で失敗する

指定したネットワークインタフェースで IPv6 が無効になっています.
IPv6 を有効にしてください ([ホストのネットワーク設定](/tixel-sdk/0.0.x/getting-started/setup/network/) 参照).

## `open` が `UdpError::AmbiguousInterface` で失敗する

複数のネットワークインタフェースから Unit が応答しました.
[`TransportOption`](/tixel-sdk/0.0.x/api/basics/transport-option/#interface) の `iface` で使うインタフェースを指定してください.

## `open` が `UdpError::DeviceCountMismatch` で失敗する

`Geometry` に指定した Unit の台数と, 実際に接続されている Unit の台数が一致しません.
`Geometry` の台数と, 全 Unit の電源・Ethernet ケーブルの接続を確認してください.

## プログラムを終了しても超音波が止まらない

仕様です.
Unit はプログラムの終了後も直前の出力を続けます.
出力を止めるには, 終了前に無音の [`Pattern`](/tixel-sdk/0.0.x/api/command/pattern/) を送ってください.
ホストのクラッシュなどに備える場合は, [フェイルセーフ](/tixel-sdk/0.0.x/guide/failsafe/) を設定します.

## 複数の Unit の出力がずれている

Unit の電源を別々に入れた場合などには, Unit 間で Modulation や STM の再生位置がずれます.
`Controller::realign` で揃え直してください ([複数 Unit](/tixel-sdk/0.0.x/getting-started/tutorial/multiple-unit/#unit-間の同期) 参照).

## Silencer の設定でエラーになる

Silencer の補間完了時間が, Pattern (STM) のサンプリング周期より長いです.
`PayloadError::SilencerConstraint` または `ErrorKind::InvalidSilencerSetting` になります.
対処方法は [チュートリアル/静音化](/tixel-sdk/0.0.x/getting-started/tutorial/silencer/) を参照してください.
