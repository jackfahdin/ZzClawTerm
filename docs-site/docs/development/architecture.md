# 架构说明

ZzClawTerm 的主界面由 Rust 和 GPUI 绘制。主程序工作区负责交互、终端和数据管理；可选原生组件单独编译与发布。下图按职责分组，省略部分 `zzclawterm-` 前缀。精确依赖关系以各 crate 的 `Cargo.toml` 为准。

## 整体分层

```text
zzclawterm-app → zzclawterm-desktop (AppShell / ZzClawTermApp)
                   ├─ zzclawterm-ui + *-gpui + zzclawterm-i18n
                   ├─ zzclawterm-terminal-runtime → terminal / transport / recording
                   ├─ zzclawterm-files / remote-ops / preview
                   ├─ zzclawterm-store / sync / cloud-storage
                   ├─ zzclawterm-ai-client / agent-client / mcp-host
                   ├─ zzclawterm-automation-runtime / completion-runtime
                   ├─ zzclawterm-translation-client / updater
                   └─ zzclawterm-plugin-host → IPC → zzclawterm-plugins/native
```

`zzclawterm-core` 定义不依赖 UI 的模型、格式与策略。`zzclawterm-desktop` 负责组合功能、校验会话和协调任务。界面控件与字体由 `zzclawterm-ui` 提供；各展示 crate 接收快照并返回类型明确的交互事件。文件、传输和监控的任务分工见[运行时开发](./backend.md)。

## 启动流程

`crates/zzclawterm-app/src/main.rs` 是应用入口：

1. 解析运行目录并初始化日志。
2. 向 GPUI 注册嵌入资源和共享组件。
3. 创建原生根窗口和 `AppShell` Entity。
4. `AppShell` 启动 `StoreRuntime`，异步加载启动快照。
5. 数据验证成功后创建 `ZzClawTermApp`，再恢复窗口布局和会话。

`AppShell` 还负责加载、恢复、退出前 flush 等应用级生命周期。数据库启动失败时会进入恢复界面，而不是用未验证的数据继续创建主应用状态。

## 状态所有权

`ZzClawTermApp` 是 GPUI 组合中心，但主要 UI 域由 focused feature state 管理，例如连接、会话、终端、传输、设置、安全、AI、同步和远程操作。

每份状态只有一个可写 owner。当前独立 Entity store 只拥有 `ZzClawTermApp` 不拥有的状态：

- `StartupRestoreStore`：启动恢复队列
- `OverlayStore`：快速切换 overlay

视图直接读取权威状态构造 GPUI element。不要建立同帧 publish/read-back 的只读镜像，也不要在 feature state 和 Entity 中同时保存可变副本。

## 终端数据流

```text
PTY / SSH / Telnet / Serial
   → zzclawterm-transport (SessionEvent)
   → zzclawterm-terminal-runtime (ingress, frame worker)
   → zzclawterm-terminal (parser, grid, snapshot)
   → zzclawterm-desktop (session, viewport, window)
   → zzclawterm-terminal-gpui (layout, input, paint)
```

后台通过有界队列交付输出。终端运行时负责帧任务、分段搜索和事件合并；会话在窗口间移动时，桌面层暂停输入事件流、排空有序任务并移交 `TerminalFrameSession`。终端状态机负责控制序列、编码、Kitty graphics 和 Sixel，绘制层不重新解析输出。

## 持久化与兼容性

`zzclawterm-store` 通过专用 `StoreRuntime` 执行数据库工作，桌面层使用 UI client 或 blocking client 提交有类型的请求。GPUI 视图不直接访问 redb。

配置模型、备份格式、云同步文档和加密策略等 schema-neutral 合约位于 `zzclawterm-core`。数据库实现与旧数据读取位于 `zzclawterm-store`。现有 table 名、key、字段名、加密前缀、`.zz` 备份和 Dragonfly fallback 都属于兼容性边界。

## 原生组件与进程边界

- **RDP Builtin 和 VNC**：`zzclawterm-remote-desktop` 管理会话、帧缓冲、输入、证书策略和剪贴板。服务端数据由独立助手解码；解码异常须通过 IPC 上报，VNC 只读、共享和剪贴板策略也要在助手中生效。
- **Windows 原生 RDP**：用户明确选择时，在应用进程内使用系统 ActiveX/ATL 组件。COM 对象只在创建它的 UI/STA 线程使用。
- **其他助手**：SPICE、Android、Android MTP、Windows x64 托管 X11 以及 Windows 和普通 Linux 构建的 Browser 由[插件仓库](https://github.com/jackfahdinfork/zzclawterm-plugins/tree/zzclawterm/native)维护。macOS 内嵌浏览器使用系统 WKWebView。
- **协议与分发**：应用锁定原生协议的 Git 修订。`zzclawterm-plugin-host` 负责验证并安装[独立发布的组件](https://github.com/jackfahdin/ZzClawTerm/blob/master/NATIVE_COMPONENTS.md)。应用自身由 `zzclawterm-updater` 检查、下载、验签和准备安装；桌面层负责调度、退出确认和进度界面。

## 依赖规则

展示 crate 不反向依赖 desktop、store、transport 或其他展示 crate。普通控件从 `zzclawterm-ui` 接入。各 crate 允许的依赖、测试特性和例外见[仓库约定](https://github.com/jackfahdin/ZzClawTerm/blob/master/AGENTS.md)。窗口与输入细节见 [GPUI 桌面开发](./frontend.md)。

## 终端命令补全的内部边界

`TerminalAssistState.commands` 是补全可变状态的唯一所有者：
`CommandSuggestionFeatureState` 集中管理弹窗、选择、滚动、模式、抑制原因、
待记录历史、路径运行时、搜索代次和刷新任务。输入与回显仍由 `TerminalEditingState`
管理，历史与补全客户端仍归 `CommandFeatureState`。

桌面端 `command_suggestions` 分为 `input`（输入与可用性）、`search`（调度与发布）、
`interaction`（按键与历史删除）、`fill`/`paste`（填入授权与回显确认）、
`view`（元素与布局）和 `diagnostics`。隐藏、取消及会话切换保留各自的清理语义。

候选合并和路径配额位于 core 的 `completion::merge`；runtime 的
`progressive::publish_progressively` 只等待调用者提供的 future，先发布普通候选，
路径非空时再发布一次。desktop 继续拥有路径缓存与 I/O、GPUI 任务、过期结果校验和
终端写入授权；增量结果只在会话、模式、输入版本及草稿一致时按命令内容保留选择。
