<p align="center">
  <img src="../static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">A native terminal and remote connection manager for Windows, macOS, and Linux</p>

<p align="center">
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>Stable release</strong></a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/tag/continuous-build">Daily build</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">Report an issue</a>
</p>

<p align="center">
  <a href="../../README.md">简体中文</a> · <strong>English</strong> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.fr.md">Français</a> · <a href="./README.pt-BR.md">Português (Brasil)</a> · <a href="./README.ru.md">Русский</a>
</p>

ZzClawTerm is built with Rust and GPUI. Keep a local shell and a remote server side by side, edit files over SFTP, and inspect processes and containers without leaving your SSH session. You can also open a remote desktop or connect to a device over a serial port.

## Download and install

Choose the [stable release](https://github.com/jackfahdin/ZzClawTerm/releases/latest) for everyday use or try new features in the [daily build](https://github.com/jackfahdin/ZzClawTerm/releases/tag/continuous-build).

<table>
  <thead>
    <tr><th>Platform</th><th>Package</th><th>Use case</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>.exe</code></td><td>Standard installation</td></tr>
    <tr><td align="center"><code>.zip</code></td><td>Portable copy, no installation needed</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>Install for all users (stable releases only)</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Apple silicon (M series)</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Intel processor</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04+, Debian 12+</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora, openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>Run directly after making the file executable</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>.deb</code></td><td>Compatibility package for Ubuntu 20.04 and similar systems</td></tr>
    <tr><td align="center"><code>.tar.gz</code></td><td>Portable compatibility build</td></tr>
  </tbody>
</table>

- **Architecture:** On Windows and Linux, choose `x64` for 64-bit Intel or AMD processors and `arm64` for 64-bit ARM.
- **Windows:** Run `-setup.exe` to install. For a portable copy, extract `_portable.zip` and run `ZzClawTerm.exe`. Data stays in the adjacent `data/` directory.
- **macOS:** Open the `.dmg` and drag ZzClawTerm to Applications.
- **Linux compatibility build:** Choose a file marked `glibc231`. For the portable build, run `./start-zzclawterm.sh` after extraction. These builds use a separate configuration directory.

> **Upgrading from 0.2.x to 0.3.0:** Back up your configuration and keys, quit the app, and install the new version manually. For Windows portable, replace all program files and keep your existing `data/` directory.

## Your first connection

1. Create an SSH connection with the host, port, username, and password or private key. Use **Temporary SSH** for a one-off session.
2. Open the file browser alongside the shell. It can follow the terminal's working directory and upload files after you save changes in a local editor.
3. Split the view to compare output with a local shell or another server. Minimize the window to keep sessions running. Closing the last workspace exits the app.

## Features

- **Connections:** Organize SSH, Mosh, Eternal Terminal, Telnet, serial, and local sessions in groups. Import connections from Xshell, MobaXterm, WindTerm, and other clients.
- **Transfers:** Preview and transfer files over SFTP, retry queued transfers, or use ZMODEM in the terminal.
- **Automation:** Search command history, highlight keywords, and record sessions. Save frequent tasks as quick commands or macros, or use [ZzClawScript](./en/docusaurus-plugin-content-docs/current/guide/zzclawscript.md) to respond to terminal output.
- **Monitoring:** Inspect CPU, memory, disk, network, and supported GPU and NPU metrics. Manage processes and Docker containers over SSH.
- **Networking and authentication:** Configure jump hosts, proxies, and SSH tunnels. Manage keys, host fingerprints, and one-time passwords (TOTP/HOTP).
- **Sync and backup:** Set a master password to export encrypted `.zz` backups or sync through WebDAV, S3-compatible storage, or GitHub Gist.
- **AI assistance:** Configure a model to explain selected output, diagnose errors, and suggest commands for review.

## Components and X11

SSH, local shells, serial connections, and SFTP work out of the box. Install or update optional components in **Plugins**. For offline installation, import a signed ZIP from [component releases](https://github.com/jackfahdinfork/zzclawterm-plugins/releases) without unpacking it.

| Task | Setup |
| --- | --- |
| Remote desktop | Install RDP Builtin, VNC, or SPICE. On Windows you can also select the system RDP client. |
| Android | Install Android for shell access and screen mirroring, or Android MTP for USB file transfers without USB debugging. |
| X11 forwarding | Enable X11 forwarding on the SSH connection and configure **Settings → X11**. Use ZzXsrv on Windows x64, XQuartz on macOS, or Xorg or Xwayland on Linux. |

Use **Help → Check Updates** to check GitHub Releases for app updates. Externally managed builds use their package manager. Components have a separate release cycle.

## Build from source

Install Git, Rust via rustup, and the [platform dependencies](./en/docusaurus-plugin-content-docs/current/development/setup.md). Windows builds require MSVC, the Windows SDK, and C++ ATL for the target architecture. The repository pins Rust in [rust-toolchain.toml](../../rust-toolchain.toml).

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

The executable is `target/release/zzclawterm` (`zzclawterm.exe` on Windows). For development, run `cargo run --locked -p zzclawterm-app --bin zzclawterm`.

## Origin and license

ZzClawTerm is based on [NyaTerm](https://github.com/nyakang/nyaterm) and is licensed under the [Apache License 2.0](../../LICENSE).

[Contributing](../../CONTRIBUTING.md) · [Security policy](../../SECURITY.md) · [Packaging and releases](../../scripts/release/README.md)
