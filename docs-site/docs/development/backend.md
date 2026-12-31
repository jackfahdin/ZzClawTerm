# 运行时、传输与存储开发

ZzClawTerm 的会话、文件、终端和持久化由原生 Rust 模块协作完成。按任务选择修改位置，桌面层通过有类型的结果更新 GPUI 状态。

## 从功能找到代码

| 问题 | 主要位置 |
| --- | --- |
| SSH 认证、通道、隧道、PTY、Telnet 和串口 | `zzclawterm-transport`；Mosh 和 ET 的协议状态分别在 `zzclawterm-mosh`、`zzclawterm-et` |
| SFTP 目录和文件操作、传输策略、外部编辑 | `zzclawterm-files`；桌面层负责导航、缓存、目标与上传任务 |
| 指标、进程、容器和加速卡查询 | `zzclawterm-remote-ops`；桌面层维护 SSH 连接租约和缓存 |
| 控制序列、网格和编码 | `zzclawterm-terminal`；帧队列、分段搜索和事件桥接在 `zzclawterm-terminal-runtime` |
| 录制、转录、轮转和历史搜索 | `zzclawterm-recording`；桌面层负责开始、停止与回放界面 |
| 协议助手、远程桌面和浏览器 | [原生组件与进程边界](./architecture.md#原生组件与进程边界) |

## 会话事件和取消

`zzclawterm-transport` 的 `SessionManager` 管理终端会话。`SessionEvent` 传递输出、工作目录变更、命令确认、退出和错误。保留原始字节顺序，使用有界队列处理背压。关闭会话时先取消任务并唤醒等待者，再关闭通道并回收线程，不能影响其他会话。

耗时操作在专用运行时或后台执行。桌面层在接收结果时校验会话标识和任务代次。后台线程不直接修改 GPUI，绘制逻辑不执行阻塞操作。

## StoreRuntime 与持久化

`zzclawterm-store::StoreRuntime` 拥有数据库 worker。桌面层通过 `StoreUiClient` 或 `StoreBlockingClient` 提交实现 `StoreRequest` 的 typed request，再以 task result 更新 UI。

数据库实现集中在 `zzclawterm-store/src/storage/`。修改存储时必须保持：

- 现有 redb table 名、key 和文档 key
- 序列化字段名及未知字段处理
- 主密钥 wrapping、加密前缀和 fallback 解密
- `.zz` 备份、portable snapshot 和历史格式兼容读取
- 验证成功前不覆盖用户现有数据

纯兼容模型和策略属于 `zzclawterm-core`；数据库 transaction、文件 I/O 和兼容 reader 属于 `zzclawterm-store`。

数据目录迁移、验证和恢复的约束见[存储模块说明](https://github.com/jackfahdin/ZzClawTerm/blob/master/crates/zzclawterm-store/DATA_DIRECTORY.md)。`zzclawterm-sync` 处理同步协议和策略，`zzclawterm-cloud-storage` 处理存储服务请求。云端数据通过解密、解析与校验后才能提交到本机。

## AI、翻译和更新

`zzclawterm-ai-client` 负责模型服务请求与流式响应；`zzclawterm-agent-client` 管理外部智能体进程；`zzclawterm-mcp-host` 管理本地 MCP 服务。审批、目标校验和工具执行由桌面层协调。翻译请求在 `zzclawterm-translation-client`，应用更新检查、包验证和恢复在 `zzclawterm-updater`。

## 测试

在所属 crate 中覆盖行为、失败、取消与关闭。存储变动要验证新数据往返、历史格式、错误密码和损坏数据。不要在日志、测试输出或错误中暴露凭据和真实终端内容。协议助手的生命周期测试需要在[插件工作区](./setup.md#调试原生组件)单独运行。
