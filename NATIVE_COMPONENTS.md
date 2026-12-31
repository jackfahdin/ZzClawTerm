# 原生组件安装与发布

ZzClawTerm 在“插件”中按需安装和手动更新官方原生组件。离线安装请在
[组件发布页](https://github.com/jackfahdinfork/zzclawterm-plugins/releases)
下载与当前系统、处理器架构和运行库匹配的 ZIP，然后从应用内导入，无需解压。

| 组件 | GitHub Release 标签 | 支持平台 |
| --- | --- | --- |
| RDP Builtin | `native-rdp` | Windows、macOS、Linux |
| VNC | `native-vnc` | Windows、macOS、Linux |
| SPICE | `native-spice` | Windows、macOS、Linux |
| Android | `native-android` | Windows、macOS、Linux |
| Android MTP | `native-mtp` | Windows、macOS、Linux |
| Browser | `native-browser` | Windows、Linux glibc 2.35 构建 |
| X11 Server | `x11-ipc2` | Windows x64 |

平台列只说明可用的操作系统，具体架构和运行库以该标签下的签名索引为准。
例如，Linux 兼容版的 ARM64 主程序需要 `aarch64` 与 `glibc-2.31` 同时匹配的组件；
如果只提供 `x86_64` 或 `glibc-2.35`，则该组件在此构建上不可用。

Windows Native RDP 使用系统组件。macOS 内嵌浏览器使用 WKWebView。Linux 和 macOS 的 X11 转发使用本地显示服务。普通 Wasm 扩展使用独立目录。

## 版本与验签

每个标签下的 `index.json` 包含索引原文及 Minisign 签名。应用先验证签名，再按宿主版本、
IPC 版本、目标平台和运行库选择最高兼容稳定版。例如 Linux x64 的 VNC 安装包：

```text
native-vnc/vnc-1.0.3-x86_64-unknown-linux-gnu-glibc-2.35.zip
```

下载时只允许指定 GitHub 仓库的对应版本文件，以及一次到 GitHub 附件服务的 HTTPS 跳转。
应用核对包大小、SHA-256、清单签名和文件清单。离线导入同样验证清单及文件。X11 使用独立公钥。
未发布的组件不会自动从其他服务下载。更新失败时继续使用原来的版本；更新成功后，
已打开的会话仍持有原版本，新会话使用新版本。可在插件页回退至上一个兼容版本。

## 维护与验证

Helper 和发布工具在 [zzclawterm-plugins 的 zzclawterm 分支](https://github.com/jackfahdinfork/zzclawterm-plugins/tree/zzclawterm/native)。
按该仓库的说明构建并签名。更新共享 IPC 协议时，同时更新主仓的 Cargo.toml 和 Cargo.lock。

发布前，把签名的 `index.json` 与本次发布的全部平台 ZIP 放在同一个目录，不需要旧版 ZIP。
在该组件支持的任意一个平台运行下列测试。测试会检查同版本各平台的选择结果、签名和解包内容，不执行其他平台的程序。

```sh
ZZCLAWTERM_TEST_NATIVE_COMPONENT=vnc ZZCLAWTERM_NATIVE_RELEASE=/path/to/signed \
  cargo test --locked -p zzclawterm-plugin-host --lib signed_native_release_round_trip -- --ignored

# X11 仅发布 Windows x64 包，可以在其他平台验签。
ZZCLAWTERM_X11_RELEASE=/path/to/signed-x11 \
  cargo test --locked -p zzclawterm-plugin-host --lib signed_x11_release_round_trip -- --ignored
```

发布后，取消对应 Helper 的本地路径覆盖，使用隔离的测试目录验证在线安装和重新打开：

```sh
ZZCLAWTERM_TEST_NATIVE_COMPONENT=vnc \
  cargo test --locked -p zzclawterm-plugin-host --test native_acceptance public_release_installs_and_reopens_in_isolated_registry -- --ignored
```
