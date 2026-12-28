<p align="center">
  <img src="./docs-site/static/img/zzclawterm.svg" alt="" width="88" height="88">
</p>

<h1 align="center">ZzClawTerm</h1>

<p align="center">适用于 Windows、macOS 和 Linux 的原生终端与远程连接管理工具</p>

<p align="center">
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/latest"><strong>下载正式版</strong></a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/releases/tag/continuous-build">每日构建</a> ·
  <a href="https://github.com/jackfahdin/ZzClawTerm/issues">反馈问题</a>
</p>

<p align="center">
  <strong>简体中文</strong> · <a href="./docs-site/i18n/README.en.md">English</a> · <a href="./docs-site/i18n/README.zh-TW.md">繁體中文</a> · <a href="./docs-site/i18n/README.ja.md">日本語</a> · <a href="./docs-site/i18n/README.ko.md">한국어</a> · <a href="./docs-site/i18n/README.fr.md">Français</a> · <a href="./docs-site/i18n/README.pt-BR.md">Português (Brasil)</a> · <a href="./docs-site/i18n/README.ru.md">Русский</a>
</p>

ZzClawTerm 使用 Rust 和 GPUI 开发。你可以把本地终端和 SSH 会话并排打开，一边查看服务日志，一边用本地编辑器修改远程配置并回传。调试设备时，也可以在同一个工作区打开串口和远程桌面。

## 下载与安装

日常使用推荐下载 [正式版](https://github.com/jackfahdin/ZzClawTerm/releases/latest)，想体验新功能可以试用 [每日构建](https://github.com/jackfahdin/ZzClawTerm/releases/tag/continuous-build)。

<table>
  <thead>
    <tr><th>平台</th><th>安装包</th><th>适用场景</th></tr>
  </thead>
  <tbody>
    <tr><td rowspan="3" align="center"><strong>Windows</strong></td><td align="center"><code>.exe</code></td><td>常规安装，适合日常使用</td></tr>
    <tr><td align="center"><code>.zip</code></td><td>便携版，解压即用</td></tr>
    <tr><td align="center"><code>.msi</code></td><td>为所有用户安装（仅正式版）</td></tr>
    <tr><td rowspan="2" align="center"><strong>macOS</strong></td><td align="center"><code>_arm64.dmg</code></td><td>Apple 芯片（M 系列）</td></tr>
    <tr><td align="center"><code>_x64.dmg</code></td><td>Intel 处理器</td></tr>
    <tr><td rowspan="3" align="center"><strong>Linux</strong><br><sub>glibc 2.35+</sub></td><td align="center"><code>.deb</code></td><td>Ubuntu 22.04+、Debian 12+</td></tr>
    <tr><td align="center"><code>.rpm</code></td><td>Fedora、openSUSE</td></tr>
    <tr><td align="center"><code>.AppImage</code></td><td>免安装，添加执行权限后运行</td></tr>
    <tr><td rowspan="2" align="center"><strong>Linux</strong><br><sub>glibc 2.31</sub></td><td align="center"><code>.deb</code></td><td>兼容安装版，适用于 Ubuntu 20.04 等系统</td></tr>
    <tr><td align="center"><code>.tar.gz</code></td><td>兼容便携版，解压即用</td></tr>
  </tbody>
</table>

- **选择架构**：Windows 和 Linux 上，64 位 Intel 或 AMD 处理器选 `x64`，64 位 ARM 处理器选 `arm64`。
- **Windows**：安装版选 `-setup.exe`。便携版解压 `_portable.zip` 后运行 `ZzClawTerm.exe`，数据保存在 `data/`。
- **macOS**：打开 `.dmg`，将 ZzClawTerm 拖入「应用程序」。
- **Linux 兼容版**：选择文件名带 `glibc231` 的包。便携版解压后运行 `./start-zzclawterm.sh`。兼容版与普通版的配置分开保存。

> **从 0.2.x 升级到 0.3.0**：请先备份配置和密钥，退出应用后手动安装。Windows 便携版请保留原有的 `data/`，完整替换程序文件。详见 [v0.3.0 更新说明](./scripts/release/notes/v0.3.0.md)。

## 第一次连接

1. 选择「新建连接 → SSH」，填写主机、端口和用户名，选择密码或私钥认证。无需保存连接时，可直接使用「临时 SSH」。
2. 打开会话后，在「文件浏览器」中查看远程目录。可以让目录跟随终端切换，也可以用本地编辑器修改文件并在保存后回传。
3. 打开本地终端或连接另一台主机，用横向或纵向分屏对照输出。要让会话继续运行，请最小化窗口；关闭最后一个工作区窗口会退出应用。

## 常用功能

- **连接管理**：按分组管理 SSH、Mosh、Eternal Terminal、Telnet、串口和本地终端，支持从 Xshell、MobaXterm、WindTerm 等客户端导入连接。
- **文件传输**：通过 [SFTP](./docs-site/docs/guide/file-transfer.md) 浏览和预览远程文件，用传输队列管理上传、下载和重试，也可在终端中使用 ZMODEM。
- **终端与自动化**：搜索历史命令、高亮关键词、录制会话。重复操作可保存为快捷命令或终端宏，也可以用 [ZzClawScript](./docs-site/docs/guide/zzclawscript.md) 等待提示符并按输出执行下一步。
- **主机监控**：在 SSH 会话中查看 CPU、内存、磁盘和网络使用情况，管理进程与容器。[监控面板](./docs-site/docs/guide/remote-monitoring.md) 还支持 NVIDIA GPU 和昇腾 NPU。
- **网络与认证**：配置跳板机、代理和 SSH 端口转发，管理私钥、主机指纹和一次性口令（TOTP / HOTP）。
- **同步与备份**：设置主密码后，可导出 `.zz` 加密备份，或通过 WebDAV、S3 兼容存储、GitHub Gist 等[同步配置](./docs-site/docs/guide/sync-and-backup.md)。
- **AI 助手**：配置模型后，可让助手解释选中的终端输出、分析报错或生成命令，执行前可查看命令内容。

## 原生组件与 X11

SSH、本地终端、串口和 SFTP 可直接使用。其他组件可在「插件」中按需安装和更新，也可从 [组件发布页](https://github.com/jackfahdinfork/zzclawterm-plugins/releases) 下载签名 ZIP，直接导入应用。

| 用途 | 如何启用 |
| --- | --- |
| 远程桌面 | 安装 RDP Builtin、VNC 或 SPICE。Windows 还可以直接选择系统自带的原生 RDP。 |
| Android | 终端和投屏使用 Android 组件；仅通过 USB 传文件可安装 Android MTP，无需开启 USB 调试。 |
| SSH 图形转发 | 在 SSH 连接中启用 X11 转发，再到「设置 → X11」配置本地显示服务。Windows x64 可安装 ZzXsrv，macOS 使用 XQuartz，Linux 使用 Xorg 或 Xwayland。 |

主程序可通过「帮助 → 检查更新」从 GitHub Releases 获取更新。由外部包管理器维护的版本请通过对应的包管理器升级。原生组件独立发布，支持的平台及离线安装方式见 [原生组件说明](./NATIVE_COMPONENTS.md)。

## 从源码构建

安装 Git、Rust（通过 rustup）和[平台编译依赖](./docs-site/docs/development/setup.md)。Windows 需要 MSVC、Windows SDK 和对应架构的 C++ ATL。仓库通过 [rust-toolchain.toml](./rust-toolchain.toml) 指定 Rust 版本。

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

主程序位于 `target/release/zzclawterm`（Windows 为 `zzclawterm.exe`）。开发时可直接运行 `cargo run --locked -p zzclawterm-app --bin zzclawterm`。

## 项目来源与许可

ZzClawTerm 基于 [NyaTerm](https://github.com/nyakang/nyaterm) 开发，采用 [Apache License 2.0](./LICENSE) 许可。

[贡献指南](./CONTRIBUTING.md) · [安全问题反馈](./SECURITY.md) · [打包与发布](./scripts/release/README.md)
