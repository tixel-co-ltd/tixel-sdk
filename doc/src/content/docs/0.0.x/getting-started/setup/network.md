---
title: ホストのネットワーク設定
description: UDP で Tixel と通信するためのファイアウォールと NIC の設定
sidebar:
  order: 2
slug: 0.0.x/getting-started/setup/network
---

ホストと Tixel は, UDP over IPv6 リンクローカルで通信します.
Unit 側の UDP ポートは **34997** です.

Tixel SDK を使用するには, 以下の設定が必要になります.

## IPv6 を有効にする

Tixel を接続する NIC で IPv6 が有効になっている必要があります.

* Windows: アダプタのプロパティで「インターネット プロトコル バージョン 6 (TCP/IPv6)」にチェックが入っていることを確認する
* Linux: `ip -6 addr show dev <if>` で `fe80::` から始まるアドレスが表示されることを確認する

## ファイアウォールで受信を許可する

Tixel を接続する NIC で, 送信元 UDP ポート 34997 からの受信を許可してください.

### Linux

`ufw` を使っている場合は, 次のように許可します.

```sh
sudo ufw allow in on <if> proto udp from fe80::/10 port 34997
```

`<if>` は Tixel を接続した NIC の名前 (例: `enp3s0`) に置き換えます.

### Windows

Windows Defender ファイアウォールで受信の規則を追加します.

1. **受信の規則** → **新しい規則** → **カスタム** を選ぶ
2. プロトコルの種類に **UDP** を選び, **リモート ポート** に `34997` を指定する
3. **接続を許可する** を選び, Tixel を接続した NIC のネットワークプロファイルに適用する

PowerShell (管理者) からは次のように追加できます.

```powershell
New-NetFirewallRule -DisplayName "Tixel" -Direction Inbound -Protocol UDP -RemotePort 34997 -Action Allow
```

### macOS

アプリケーションファイアウォールを有効にしている場合は, Tixel を使うアプリケーションの受信を許可します.

## 割り込みモデレーションの無効化 (推奨)

低遅延が必要な用途では, NIC の割り込みモデレーション (interrupt coalescing) を切っておくことを推奨します.

* Linux: `sudo ethtool -C <if> rx-usecs 0`
* Windows: デバイス マネージャーでアダプタのプロパティを開き, **詳細設定** の「割り込みモデレーション (Interrupt Moderation)」を「無効」にする
