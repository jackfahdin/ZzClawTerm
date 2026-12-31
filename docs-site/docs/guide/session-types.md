# 会话类型

先按用途选择连接类型，再决定是否安装组件。可以在同一工作区打开不同类型的标签页。切换标签后，侧栏可用的文件、监控和操作会随当前连接变化。

## 命令行与设备

| 连接 | 适合的任务 | 连接前准备 |
| --- | --- | --- |
| [SSH](./ssh-connection.md) | 远端 Shell、文件浏览、隧道和主机监控 | SSH 服务、用户名与认证方式。文件和监控还取决于服务端权限。 |
| 本地终端 | 在当前电脑运行 Shell | 本机可用的 Shell；可设置工作目录与登录后命令。 |
| Mosh | 网络切换或不稳定时保持交互 | 通过 SSH 启动远端 `mosh-server`，后续需要可达的 UDP 端口。 |
| Eternal Terminal（ET） | 断网后恢复远程终端 | SSH 和运行中的 ET 服务，确认 ET 的 TCP 端口可达。 |
| Telnet | 接入仅提供 Telnet 的设备 | 主机和端口。协议本身不加密，请在受信任的网络中使用。 |
| 串口 | 调试本机串口设备 | 串口访问权限，双方一致的波特率、数据位、停止位和校验设置。 |
| [Android](./android.md) | ADB 终端、设备文件和投屏 | 安装 Android 组件并完成设备授权。只用 USB 传文件时可改用 Android MTP。 |

## 文件传输

- **SFTP**：独立打开本地和远端文件，无需启动交互式 Shell。适合仅开放 SFTP 子系统的账户。
- **FTP**：使用服务器支持的 FTP、显式 FTPS 或隐式 FTPS。FTPS 是 FTP 的 TLS 选项，与基于 SSH 的 SFTP 不通用。

两种文件会话都没有交互式命令行。需要一边执行命令一边浏览文件时，使用 SSH 的文件面板。操作差异见[文件传输](./file-transfer.md)。

## 远程桌面与网页

| 连接 | 使用场景 | 组件 |
| --- | --- | --- |
| [RDP](./rdp.md) | Windows 主机或其他 RDP 服务 | RDP Builtin；Windows 也可选系统原生 RDP。 |
| [VNC](./vnc.md) | 共享已有桌面或操作虚拟机控制台 | VNC |
| [SPICE](./spice-and-browser.md) | 虚拟机图形控制台，可临时导入 `.vv` | SPICE |
| [浏览器](./spice-and-browser.md) | 在工作区打开网页或管理控制台 | Windows、Linux glibc 2.35 构建使用 Browser；macOS 使用 WKWebView。 |

要显示单个远程 Linux 图形程序，可以在 [SSH 连接中开启 X11 转发](./ssh-connection.md)，无需建立完整图形桌面。可选组件的安装方法见[安装指南](../getting-started/installation.md)。
