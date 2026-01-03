# kvm の パーミッション

```bash
<username>@<hostname>:~/repo/wasabi$ cargo run
    Finished dev [unoptimized + debuginfo] target(s) in 0.05s
     Running `bash scripts/launch_qemu.sh target/x86_64-unknown-uefi/debug/wasabi.efi`
Could not access KVM kernel module: Permission denied
qemu-system-x86_64: failed to initialize kvm: Permission denied
```

KVMモジュールへのアクセス権限がない状態です。これはWSL2上のユーザー（`<username>`）が `/dev/kvm` を操作するグループに属していないために発生します。

以下の手順で解決できます。

1. **`/dev/kvm` の所有グループを確認する**

まず、どのグループに権限があるか確認します。

```bash
ls -l /dev/kvm
```

おそらく `crw-rw---- 1 root kvm ...` のように表示され、所有グループが `kvm` になっているはずです。

2. **自分のユーザーを `kvm` グループに追加する**

ユーザー `<username>` を `kvm` グループに参加させます。

```bash
sudo usermod -aG kvm <username>
```

3. **設定を反映させる（重要）**

`usermod` は実行しただけでは現在のセッションに反映されません。一度WSLを完全に終了させるのが最も確実です。
今のWSLターミナルを閉じる。

Windows側のPowerShellを開き、以下のコマンドを打つ。

```powershell
wsl --shutdown
```

再度WSL（Ubuntuなど）を起動する。

4. **反映の確認**

WSLに戻ったら、以下のコマンドで `kvm` グループに含まれているか確認してください。

```bash
groups
```

一覧に `kvm` があれば成功です。

5. **再実行**

`cargo run` を試してください。

## もし上記でも解決しない（グループ追加してもダメな）場合

一時的な回避策として、`/dev/kvm` の権限を直接開放することもできますが、再起動のたびに必要になります。

```bash
sudo chmod 666 /dev/kvm
```
