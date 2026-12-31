# X11 转发与本地显示服务

在 SSH 连接中启用 X11 转发后，远端图形程序可以在本地显示。仅建立 SSH 连接不会启动显示服务。收到并验证图形通道的认证请求后，应用才会准备本地显示环境。准备失败只会关闭相应的图形通道。

| 平台 | 自动模式 |
| --- | --- |
| Windows x64 | 按需使用独立的 X11 组件，多个工作区共享一个托管实例。首次安装需确认。 |
| Windows ARM64 | 使用外部服务。 |
| Linux | 使用当前 DISPLAY 和对应的 Xorg 或 Xwayland 认证记录。 |
| macOS | 查找并启动已安装的 XQuartz。 |

在 **设置 → X11** 中选择本地显示服务和配置 DISPLAY，也可以在设置中搜索“X11”直接进入。

Windows x64 还可以手动启停托管服务、预览启动参数，或调整托盘、剪贴板、PRIMARY、OpenGL 和 DPI。保存参数后，在下次启动服务时应用。手动停止会断开共享实例中的图形应用。自定义程序仅对本次运行有效，不会从备份中自动执行。

Linux、macOS 和 Windows ARM64 的 X11 页只提供系统或外部显示服务设置，不显示托管控件或组件安装入口。自动模式优先使用已指定的 DISPLAY。外部模式不会启动托管实例，应用也不会关闭系统或用户自行启动的服务。首次安装期间如果图形通道超时，请在安装完成后重新运行远端图形程序。

## 认证与回收

每个启用 X11 的 SSH 标签页使用独立连接。转发前先校验该会话的临时凭据，再替换为本地显示服务的凭据。外部服务只查询对应 DISPLAY 的认证信息。托管服务使用私有 Xauthority 文件和 Windows 作业对象。Windows 托管的 ZzXsrv 监听所有 IPv4 网卡。局域网访问还需要防火墙放行和有效的 Xauthority 凭据。自定义程序的监听范围由程序本身决定。

同一托管服务上的图形程序共享桌面，彼此并不隔离。剪贴板默认关闭。即使所有图形通道都已关闭，托管服务也会继续运行，直到手动停止或退出应用。服务异常退出后，下次有效请求可以重新启动。

## Windows x64 本地联调

使用与应用匹配的 IPC v2 Helper。将 ZzXsrv 便携包解压到 Helper 旁边的 `vcxsrv` 子目录，确保其中直接包含 `vcxsrv.exe`、`xkbcomp.exe`、DLL、字体和 `xkbdata`。已有联调包解压后即为此结构，无需通过插件页导入。

联调优先使用[插件仓库准备脚本](https://github.com/jackfahdinfork/zzclawterm-plugins/blob/zzclawterm/native/scripts/release/prepare_x11.py)固定的 ZzXsrv 精简便携包。核对包内 `vcxsrv/SOURCE.json` 中的来源和修订号；例如 v21.1.16.2 的精简包来自 `fb640c48`。组件和 ZzXsrv 有各自的版本号。

完全退出应用，在 Helper 所在目录打开 PowerShell，将第二行替换为实际的应用路径：

```powershell
$env:ZZCLAWTERM_X11_HELPER = (Resolve-Path '.\zzclawterm-x11-helper.exe').Path
& 'C:\ZzClawTerm\ZzClawTerm.exe'
```

在 X11 设置中选择“ZzClawTerm 内置服务”，保留默认的 X Server 路径，保存后打开“启用 X Server”开关。将鼠标悬停在状态图标上可查看显示编号和实际监听的 IPv4 DISPLAY 地址。通过启用 X11 转发的 SSH 连接运行远端图形程序，确认能显示窗口。测试结束后退出应用并关闭该 PowerShell 窗口，后续正常启动时即恢复默认组件选择。

## 验证

运行 `cargo test -p zzclawterm-x11` 检查进程管理和认证。安装 Xvfb 的 Linux 环境还可以运行：

```sh
cargo test -p zzclawterm-x11 --test xorg -- --ignored
```

Windows 的组件构建和运行测试位于 `jackfahdinfork/zzclawterm-plugins`。图形窗口、剪贴板、多屏和 DPI 仍需在实际桌面环境验证。
