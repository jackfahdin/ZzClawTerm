<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">Windows、macOS、Linux 向けのネイティブ端末・リモート接続管理ツール</p>

<p align="center">
  <a href="https://jackfahdin.github.io/en/projects/zzclawterm/">プロジェクトページ</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>安定版をダウンロード</strong></a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/intro.md">マニュアル（英語）</a> ·
  <a href="./en/docusaurus-plugin-content-docs/current/getting-started/upgrade.md">更新と復元</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">問題を報告</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <strong>日本語</strong> · <a href="./README.ko.md">한국어</a> · <a href="./README.fr.md">Français</a> · <a href="./README.pt-BR.md">Português (Brasil)</a> · <a href="./README.ru.md">Русский</a>
</p>

ZzClawTerm は Rust と GPUI で開発されています。ローカル端末と SSH セッションを並べて表示し、リモートファイルの編集やプロセス、Docker コンテナの確認ができます。シリアル機器やリモートデスクトップにも接続できます。

## ダウンロードとインストール

[最新の安定版](https://github.com/jackfahdin/ZzClawTerm/releases/latest)から、OS と CPU に合うパッケージを選んでください。

<table>
  <thead>
    <tr><th>OS</th><th>パッケージ</th><th>用途・対象環境</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>-setup.exe</code></td><td>通常のインストール</td></tr>
    <tr><td align="center"><code>_portable.zip</code></td><td>展開して使うポータブル版</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>すべてのユーザー向けにインストール（安定版のみ）</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Apple シリコン（M シリーズ）</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Intel プロセッサ</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04 以降、Debian 12 以降</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora、openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>実行権限を付けて直接起動</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>_glibc231.deb</code></td><td>Ubuntu 20.04 などに対応する互換版</td></tr>
    <tr><td align="center"><code>_glibc231.tar.gz</code></td><td>互換版のポータブルパッケージ</td></tr>
  </tbody>
</table>

- **アーキテクチャ**：Windows と Linux では、64 ビットの Intel / AMD は `x64`、64 ビットの ARM は `arm64` を選びます。
- **Windows**：通常は `-setup.exe` を実行します。ポータブル版は `_portable.zip` を展開して `ZzClawTerm.exe` を起動します。データは `data/` に保存されます。
- **macOS**：`.dmg` を開き、ZzClawTerm を「アプリケーション」にドラッグします。
- **Linux 互換版**：ファイル名に `glibc231` を含むものを選びます。ポータブル版は展開後に `./start-zzclawterm.sh` で起動します。互換版の設定は通常版とは別に保存されます。

> **0.2.x から 0.3.x への移行**：設定と鍵をバックアップし、アプリを終了して手動でインストールしてください。Windows ポータブル版では `data/` を残し、プログラムファイルをすべて入れ替えます。

## 使い方

- 「新規接続」で SSH を選び、ホスト名、ポート、ユーザー名、認証情報を入力します。接続を保存しない場合は「一時 SSH」を使います。
- SFTP でファイルを開き、ローカルエディタで保存した変更をサーバーに転送できます。画面を分割して複数の端末を比較できます。
- Mosh、Eternal Terminal、Telnet のほか、踏み台ホストや SSH ポート転送にも対応しています。定型作業はマクロや ZzClawScript で自動化できます。
- 単独の SFTP 接続や FTP/FTPS でファイルを転送できます。監視ダッシュボードでは複数のホストを比較できます。内蔵ブラウザーは Windows と通常版 Linux では Browser コンポーネント、macOS では WKWebView を使います。
- AI アシスタントで出力の意味やコマンドの候補を確認できます。暗号化した `.zz` バックアップにはファイル用のパスワードを設定します。マスターパスワードを設定すると、WebDAV、S3 互換ストレージ、GitHub Gist で選択したデータを同期できます。

## 追加コンポーネントと X11

「プラグイン」から RDP Builtin、VNC、SPICE、Android をインストール・更新できます。[配布ページ](https://github.com/jackfahdinfork/zzclawterm-plugins/releases) の署名付き ZIP もそのままインポートできます。Windows 標準の RDP も利用できます。Android MTP では USB デバッグを有効にせずにファイルを転送できます。

SSH 接続で X11 転送を有効にし、「設定 → X11」で表示先を指定します。Windows x64 では ZzXsrv、macOS では XQuartz、Linux では Xorg または Xwayland を使います。

## ソースからビルド

Git、rustup、[各 OS の開発用パッケージ](./en/docusaurus-plugin-content-docs/current/development/setup.md) をインストールしてから実行します。

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

ZzClawTerm は [NyaTerm](https://github.com/nyakang/nyaterm) をベースに開発され、[Apache License 2.0](../../LICENSE) で公開されています。
