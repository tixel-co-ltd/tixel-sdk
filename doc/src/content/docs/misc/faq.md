---
title: FAQ
description: よくある質問
sidebar:
  order: 1
---

## `open` が `NetworkError::NoDeviceFound` で失敗する

デバイスがどのネットワークインタフェースからも応答しませんでした.
以下を確認してください.

- デバイスの電源が入っていて, PC と Ethernet ケーブルで接続されているか.
- ホストのファイアウォールが, 送信元 UDP ポート 34997 からの受信を許可しているか ([ホストのネットワーク設定](/tixel-sdk/getting-started/setup/network/) 参照).

## `open` が `NetworkError::NoLinkLocalAddress` で失敗する

指定したネットワークインタフェースで IPv6 が無効になっています.
IPv6 を有効にしてください ([ホストのネットワーク設定](/tixel-sdk/getting-started/setup/network/) 参照).

## `open` が `NetworkError::AmbiguousInterface` で失敗する

複数のネットワークインタフェースからデバイスが応答しました.
[`TransportOption`](/tixel-sdk/api/basics/transport-option/#interface) の `iface` で使うインタフェースを指定してください.

## `open` が `NetworkError::DeviceCountMismatch` で失敗する

`Geometry` に指定したデバイスの台数と, 実際に接続されているデバイスの台数が一致しません.
`Geometry` の台数と, 全デバイスの電源・Ethernet ケーブルの接続を確認してください.

## プログラムを終了しても超音波が止まらない

仕様です.
デバイスはプログラムの終了後も直前の出力を続けます.
出力を止めるには, 終了前に無音の [`Pattern`](/tixel-sdk/api/command/pattern/) を送ってください.
ホストのクラッシュなどに備える場合は, [フェイルセーフ](/tixel-sdk/guide/failsafe/) を設定します.

## 複数のデバイスの出力がずれている

デバイスの電源を別々に入れた場合などには, デバイス間で Modulation や STM の再生位置がずれます.
`Synchronize` を送って揃え直してください ([複数デバイス](/tixel-sdk/getting-started/tutorial/multiple-devices/#デバイス間の同期) 参照).

## Silencer の設定でエラーになる

Silencer の補間完了時間が, Pattern (STM) のサンプリング周期より長いです.
`PayloadError::SilencerConstraint` または `ErrorKind::InvalidSilencerSetting` になります.
対処方法は [チュートリアル/静音化](/tixel-sdk/getting-started/tutorial/silencer/) を参照してください.
