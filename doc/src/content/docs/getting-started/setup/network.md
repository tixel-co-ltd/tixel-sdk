---
title: ホストのネットワーク設定
description: UDP で Tixel と通信するためのファイアウォールと NIC の設定
sidebar:
  order: 3
---

ホストと Tixel は, UDP over IPv6 リンクローカルで通信する.
Unit 側の UDP ポートは **34997** である.

ホストの NIC に IP アドレスを設定する必要はなく, root / 管理者権限も要らない.
Unit を接続した NIC は自動で検出される.
ただし, 以下の設定が必要になる.

## IPv6 を有効にする

Tixel を接続する NIC で IPv6 が有効になっている必要がある.
IPv6 を無効にした NIC にはリンクローカルアドレスが付かないため, 通信できない.

- Windows: アダプタのプロパティで「インターネット プロトコル バージョン 6 (TCP/IPv6)」にチェックが入っていることを確認する
- Linux: `ip -6 addr show dev <if>` で `fe80::` から始まるアドレスが表示されることを確認する

## ファイアウォールで受信を許可する

Unit の検出と初期化では, ホストはマルチキャストアドレスへ要求を送り, Unit はそれぞれ自分のアドレスから返信する.
返信は送信先とは別のアドレスから届くので, ファイアウォールの設定によっては返信が弾かれる.
返信が弾かれると Unit を検出できない.
そのため, Tixel を接続する NIC で, 送信元 UDP ポート 34997 からの受信を許可すること.

### Linux

`ufw` を使っている場合は, 次のように許可する.

```sh
sudo ufw allow in on <if> proto udp from fe80::/10 port 34997
```

`<if>` は Tixel を接続した NIC の名前 (例: `enp3s0`) に置き換える.

### Windows

Windows Defender ファイアウォールで受信の規則を追加する.

1. **受信の規則** → **新しい規則** → **カスタム** を選ぶ
1. プロトコルの種類に **UDP** を選び, **リモート ポート** に `34997` を指定する
1. **接続を許可する** を選び, Tixel を接続した NIC のネットワークプロファイルに適用する

PowerShell (管理者) からは次のように追加できる.

```powershell
New-NetFirewallRule -DisplayName "Tixel" -Direction Inbound -Protocol UDP -RemotePort 34997 -Action Allow
```

### macOS

アプリケーションファイアウォールを有効にしている場合は, Tixel を使うアプリケーションの受信を許可する.

## NIC の指定

デフォルトでは, SDK はリンクローカルアドレスを持つすべての NIC に問い合わせ, Unit が応答した NIC を使う.
複数の NIC から応答があった場合はエラーになるので, [`TransportOption`](/tixel-sdk/api/basics/transport-option/) の `iface` で NIC の名前を指定する.

```rust
let option = TransportOption {
    iface: Interface::Name("enp3s0".into()),
    ..Default::default()
};
```

## 割り込みモデレーションの無効化

NIC の割り込みモデレーション (interrupt coalescing) は, 受信の遅延を増やしばらつかせる.
低遅延が必要な用途では, 切っておくことを推奨する.

- Linux: `sudo ethtool -C <if> rx-usecs 0`
- Windows: デバイス マネージャーでアダプタのプロパティを開き, **詳細設定** の「割り込みモデレーション (Interrupt Moderation)」を「無効」にする
