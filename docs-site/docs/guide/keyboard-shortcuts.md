# 快捷键

下表列出 v0.3.3 的默认组合。自定义后以「设置 → 快捷键」为准。终端中 `Ctrl+C` 通常会中断正在运行的命令，复制请用下表的「复制」组合。系统或桌面环境可能优先处理某些按键，例如 macOS 的 `Cmd+Tab`。

## 终端操作

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 复制选区；无选区时复制可见终端文本 | `Ctrl+Insert` 或 `Ctrl+Shift+C` | `Cmd+Shift+C` |
| 粘贴 | `Ctrl+Shift+V` 或 `Shift+Insert` | `Cmd+Shift+V` 或 `Shift+Insert` |
| 粘贴选定的文本 | `Ctrl+Shift+X` | `Cmd+Shift+X` |
| 查找 | `Ctrl+Shift+F` | `Cmd+Shift+F` |
| 清除全部输出和回滚历史 | `Ctrl+Alt+Shift+L` | `Cmd+Option+Shift+L` |
| 上一命令 | `Ctrl+Shift+←` | `Cmd+Shift+←` |
| 下一命令 | `Ctrl+Shift+→` | `Cmd+Shift+→` |
| 选择命令块 | `Ctrl+Shift+/` | `Cmd+Shift+/` |
| 清屏 | `Ctrl+L` | `Cmd+L` |
| 全选 | `Ctrl+Shift+A` | `Cmd+Shift+A` |
| 切换本地模式 | `Ctrl+Enter` | `Cmd+Enter` |
| 管理同步组 | `Ctrl+Shift+G` | `Cmd+Shift+G` |
| 显示命令建议 | `Alt+R` | `Option+R` |
| 开始或停止录制 | `Ctrl+Alt+R` | `Cmd+Option+R` |

## 标签与会话

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 打开已保存连接 | `Ctrl+Shift+T` | `Cmd+Shift+T` |
| 打开新建会话菜单 | `Ctrl+Shift+O` | `Cmd+Shift+O` |
| 临时连接 | `Ctrl+Alt+N` | `Cmd+Option+N` |
| 打开命令面板 | `Ctrl+Shift+S` | `Cmd+Shift+S` |
| 新建本地终端 | `Ctrl+反引号` | `Cmd+反引号` |
| 关闭当前标签 | `Ctrl+Shift+W` | `Cmd+W` 或 `Cmd+Shift+W` |
| 下一个标签 | `Ctrl+Tab` | `Cmd+Tab` |
| 上一个标签 | `Ctrl+Shift+Tab` | `Cmd+Shift+Tab` |
| 下一个终端区域 | 未绑定 | 未绑定 |
| 上一个终端区域 | 未绑定 | 未绑定 |
| 切换到第 1–8 个标签，9 为最后一个 | `Ctrl+1–9` | `Cmd+1–9` |
| 复制会话 | `Ctrl+Shift+D` | `Cmd+Shift+D` |
| 复用 SSH 连接 | `Ctrl+Shift+M` | `Cmd+Shift+M` |
| 复制会话并执行命令 | `Ctrl+Alt+D` | `Cmd+Option+D` |
| 复用 SSH 连接并执行命令 | `Ctrl+Alt+M` | `Cmd+Option+M` |

## 视图与布局

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 切换左侧边栏 | `Ctrl+Shift+E` | `Cmd+Shift+E` |
| 切换右侧边栏 | `Ctrl+Shift+B` | `Cmd+Shift+B` |
| 聚焦当前分屏 | `Ctrl+Shift+Enter` | `Cmd+Shift+Enter` |
| 切换工作区专注模式 | `Alt+Enter` | `Option+Enter` |
| 使用标准工作区布局 | 未绑定 | 未绑定 |
| 使用紧凑工作区布局 | 未绑定 | 未绑定 |
| 打开工作区布局菜单 | 未绑定 | 未绑定 |
| 原生全屏 | `F11` | `Ctrl+Cmd+F` |
| RDP 全屏 | `Ctrl+Shift+Alt+F11` | `Ctrl+Shift+Option+F11` |
| 放大 | `Ctrl+=` 或 `Ctrl+Shift+=` | `Cmd+=` 或 `Cmd+Shift+=` |
| 缩小 | `Ctrl+-` | `Cmd+-` |
| 重置缩放 | `Ctrl+0` | `Cmd+0` |
| 打开设置 | `Ctrl+,` | `Cmd+,` |
| 显示／隐藏 AI 助手 | `Ctrl+Alt+I` | `Cmd+Option+I` |
| 显示／隐藏快捷命令面板 | `Ctrl+Shift+P` | `Cmd+Shift+P` |
| 填入浏览器登录表单 | `Ctrl+Shift+U` | `Cmd+Shift+U` |

## 文件、连接与安全

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 重命名文件/目录 | `F2` | `F2` |
| 上传文件 | `F3` | `F3` |
| 下载选中 | `F4` | `F4` |
| 复制所选已保存连接副本 | `Ctrl+Alt+C` | `Cmd+Option+C` |
| 锁定屏幕 | `Ctrl+Shift+L` | `Cmd+Shift+L` |

文件操作需要文件浏览器获得焦点。「打开命令面板」可搜索标签、正在连接的会话和已保存连接；「显示／隐藏快捷命令面板」用于查找和执行[快捷命令](./quick-commands.md)。

## 全局窗口快捷键

在「设置 → 常规」录入组合键，即使 ZzClawTerm 不在前台，也能隐藏或恢复工作区窗口。会话继续运行。该组合仅在本机保存，不参与快捷键云同步。Linux 需要 X11 桌面会话。若系统提示已占用，请换一组组合键。

## 自定义快捷键

在 **设置 → 快捷键** 中，可以给同一动作绑定多组按键，也可以禁用它的快捷键。

- 点击 **新增** 后，按下新组合，再按回车或点击 **确定**，原有组合会一并保留。例如在 Windows 上给终端粘贴新增 `Ctrl+V` 后，仍可使用 `Ctrl+Shift+V` 和 `Shift+Insert`
- 点击 **编辑**，录制一组按键后按回车或点击 **确定**，即可替换整组快捷键。即使录制的是默认组合之一，也只保留这一组。
- 点击 **编辑** 后，留空并直接点击 **确定**，该组合会被释放，条目会显示 **已禁用**
- 新组合已被占用时会提示冲突对象，不会覆盖
- **恢复默认** 会还原该动作的全部默认组合。如有组合已被其他动作占用，请先释放它。**全部重置** 会同时还原所有动作。
- 搜索框按名称过滤

**切换到标签 1-9** 是一条模板快捷键，录制时需要按下修饰键加数字 `1`，运行时自动展开到 `1` 到 `9`。

点击设置页底部的 **应用** 保存更改。完整 `.zz` 备份会保留自定义组合和禁用状态。云同步启用 **快捷键（按平台隔离）** 类别时，这些设置会在同平台设备间同步。

## 命令备注快捷键（开发中）

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 聚焦命令备注 | `Ctrl+Alt+Shift+N` | `Cmd+Option+Shift+N` |
| 打开命令备注面板 | `Ctrl+Alt+Shift+M` | `Cmd+Option+Shift+M` |
