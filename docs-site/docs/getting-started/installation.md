# 下载与安装

从 [GitHub 正式版](https://github.com/jackfahdin/ZzClawTerm/releases/latest) 的 **Assets** 中选择一个安装包。Intel、AMD 的 64 位处理器选 `x64`，64 位 ARM 和 Apple 芯片选 `arm64`。已有配置时先看[升级与恢复](./upgrade.md)。

## Windows

Windows 10 / 11 可选三种方式：

- **安装版**：双击 `-setup.exe`，按向导安装。个人电脑通常选这个。
- **便携版**：将 `_portable.zip` 完整解压到可写目录，运行 `ZzClawTerm.exe`。保留同目录的 `zzclawterm-portable` 标记、`conpty/` 和助手程序。首次启动会创建或使用 `data/`。
- **MSI**：适合为所有用户安装或统一部署，仅正式版提供。

## macOS

在「关于本机」中查看芯片。macOS 12 及以上，Apple 芯片选 `_arm64.dmg`，Intel 选 `_x64.dmg`。打开磁盘映像，把 ZzClawTerm 拖入「应用程序」，推出映像后从应用程序目录启动。

`.app.tar.gz` 供更新器使用。若系统拒绝打开，先确认来自本项目的 Release、架构正确且文件完整。可用 `shasum -a 256 文件名.dmg` 与同一版本的 `SHA256SUMS` 对照。哈希不一致时重新下载。

## Linux

在终端运行 `ldd --version` 查看 glibc 版本，运行 `uname -m` 查看架构。`x86_64` 对应 `x64`，`aarch64` 对应 `arm64`。

| 环境 | 安装方式 |
| --- | --- |
| glibc 2.35 及以上 | Debian / Ubuntu 选普通 `.deb`，Fedora 等选 `.rpm`。也可以为 `.AppImage` 添加执行权限后直接运行。 |
| glibc 2.31 至 2.34，如 Ubuntu 20.04 | 选带 `_glibc231` 的 `.deb`，或将 `_glibc231.tar.gz` 解压到可写目录，在该目录运行 `./start-zzclawterm.sh`。 |

普通版需要可用的图形驱动和 X11 或 Wayland 桌面。兼容版遇到图形问题时可在 X11 会话中运行 `zzclawterm-compat --software`，压缩包则用 `./start-zzclawterm.sh --software`。详见[兼容版离线说明](https://github.com/jackfahdin/ZzClawTerm/blob/master/scripts/compat/linux-focal/OFFLINE-README.zh-CN.md)。

## 安装可选组件

本地终端、SSH、独立 SFTP 和串口可直接使用。需要 RDP Builtin、VNC、SPICE、Android、Android MTP、Browser 或 X11 Server 时，在「插件」中安装适用的组件。

主程序支持的架构可能比组件多。例如，Linux ARM64 兼容版需要同时匹配 `aarch64` 和 `glibc-2.31` 的组件，缺少对应包时不能改用其他架构或普通版组件。

离线使用时，从[组件发布页](https://github.com/jackfahdinfork/zzclawterm-plugins/releases) 下载匹配系统、架构和运行库的签名 ZIP，在「插件」中从文件导入，**不用解压**。Windows 原生 RDP、macOS 系统浏览器和 macOS / Linux 的外部 X 服务不需要对应的托管组件。

接下来试试[第一次连接](./quick-start.md)，或查看[会话类型](../guide/session-types.md)。从源码运行见[开发环境](../development/setup.md)。
