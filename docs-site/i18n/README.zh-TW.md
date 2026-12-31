<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">適用於 Windows、macOS 和 Linux 的原生終端機與遠端連線管理工具</p>

<p align="center">
  <a href="https://jackfahdin.github.io/projects/zzclawterm/">專案首頁</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>下載正式版</strong></a> ·
  <a href="../docs/intro.md">使用手冊</a> ·
  <a href="../docs/getting-started/upgrade.md">升級與還原</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">回報問題</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <strong>繁體中文</strong> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.fr.md">Français</a> · <a href="./README.pt-BR.md">Português (Brasil)</a> · <a href="./README.ru.md">Русский</a>
</p>

ZzClawTerm 以 Rust 和 GPUI 開發。你可以並排開啟本機終端機和遠端主機，在 SSH 工作階段旁瀏覽檔案、編輯設定、查看程序和 Docker 容器，也可以透過序列埠連接裝置或開啟遠端桌面。

## 下載與安裝

請依作業系統和處理器架構，從[最新正式版](https://github.com/jackfahdin/ZzClawTerm/releases/latest)的附件選擇安裝檔。

<table>
  <thead>
    <tr><th>平台</th><th>安裝套件</th><th>適用情境</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>-setup.exe</code></td><td>一般安裝</td></tr>
    <tr><td align="center"><code>_portable.zip</code></td><td>可攜版，解壓縮即可使用</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>為所有使用者安裝（僅限正式版）</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Apple 晶片（M 系列）</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Intel 處理器</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04+、Debian 12+</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora、openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>加上執行權限即可使用</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>_glibc231.deb</code></td><td>相容安裝版，適用於 Ubuntu 20.04 等系統</td></tr>
    <tr><td align="center"><code>_glibc231.tar.gz</code></td><td>相容可攜版，解壓縮即可使用</td></tr>
  </tbody>
</table>

- **選擇架構**：Windows 和 Linux 的 64 位元 Intel 或 AMD 處理器選 `x64`，64 位元 ARM 處理器選 `arm64`。
- **Windows**：安裝版選 `-setup.exe`。可攜版請解壓縮 `_portable.zip`，再執行 `ZzClawTerm.exe`，資料保存在 `data/`。
- **macOS**：開啟 `.dmg`，將 ZzClawTerm 拖到「應用程式」。
- **Linux 相容版**：選擇檔名含 `glibc231` 的套件。可攜版解壓縮後請執行 `./start-zzclawterm.sh`。相容版與一般版的設定位於不同目錄。

> **從 0.2.x 升級至 0.3.x**：請先備份設定和金鑰，結束應用程式後手動安裝。Windows 可攜版請保留原有的 `data/` 資料夾，完整替換程式檔案，再執行 `ZzClawTerm.exe`。

## 開始使用

1. 選擇「新增連線 → SSH」，填入主機、連接埠、使用者名稱及驗證資訊。若不想儲存連線，請選「臨時 SSH」。
2. 在終端機旁開啟 SFTP 檔案瀏覽器。本機編輯器儲存檔案後，可將變更傳回遠端。
3. 用分割畫面比對不同主機的輸出。若要保留工作階段，請將視窗最小化；關閉最後一個工作區會結束程式。

## 常用功能

- 管理 SSH、Mosh、Eternal Terminal、Telnet、序列埠和本機終端機。支援跳板主機、代理伺服器、SSH 連接埠轉送及一次性密碼。
- 搜尋指令記錄、標示關鍵字、錄製終端機巨集，或用 ZzClawScript 等待提示並執行下一步。
- 透過 SSH 查看資源使用情形、程序和容器。設定 AI 模型後，可解讀選取的輸出並產生指令。
- 除了 SSH 側欄，也可以單獨建立 SFTP 或 FTP/FTPS 連線。監控看板可比較多台主機；內嵌瀏覽器在 Windows 和一般 Linux 版本使用 Browser 元件，macOS 使用 WKWebView。
- 匯出加密的 `.zz` 備份時需設定檔案密碼。設定主密碼後，可透過 WebDAV、相容 S3 的儲存服務或 GitHub Gist 同步選取的設定。

## 原生元件與 X11

在「外掛」中安裝或更新 RDP Builtin、VNC、SPICE 和 Android 元件，或從[元件發行頁](https://github.com/jackfahdinfork/zzclawterm-plugins/releases) 下載已簽章的 ZIP 並直接匯入。Windows 也可使用系統內建 RDP。透過 USB 傳輸檔案可使用 Android MTP，無需啟用 USB 偵錯。

在 SSH 連線中啟用 X11 轉送後，到「設定 → X11」選擇本機顯示服務。Windows x64 可安裝 ZzXsrv，macOS 使用 XQuartz，Linux 使用 Xorg 或 Xwayland。

## 從原始碼建置

安裝 Git、rustup 和[平台相依套件](./en/docusaurus-plugin-content-docs/current/development/setup.md) 後執行：

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

ZzClawTerm 基於 [NyaTerm](https://github.com/nyakang/nyaterm) 開發，採用 [Apache License 2.0](../../LICENSE) 授權。
