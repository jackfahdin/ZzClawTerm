# 贡献指南

可以通过[反馈问题](https://github.com/jackfahdin/ZzClawTerm/issues)、复现故障、校对翻译、改进示例或提交代码参与项目。报告问题请写明应用版本、平台、安装方式、复现步骤和预期结果。涉及敏感信息时按[安全报告说明](https://github.com/jackfahdin/ZzClawTerm/blob/master/SECURITY.md)处理。

## 提交修改

1. 阅读[仓库约定](https://github.com/jackfahdin/ZzClawTerm/blob/master/AGENTS.md)和[贡献说明](https://github.com/jackfahdin/ZzClawTerm/blob/master/CONTRIBUTING.md)。在自己的 fork 中从 `master` 创建工作分支。
2. 根据[架构说明](./architecture.md)确定负责该行为的 crate，新增或调整相邻的行为测试。助手功能在独立的插件工作区修改。
3. 运行[相关检查](./setup.md#验证修改)。说明测试的操作系统和没有验证的部分。涉及窗口、剪贴板、输入法或终端交互时，应在对应平台实际试用。
4. 按功能拆分提交，标题使用 `type(scope): 摘要`，例如 `fix(terminal): 修正分屏边缘的补全弹窗位置`。向 `master` 提交 PR，说明使用场景、修改后行为、相关问题和验证结果。

## 文档与翻译

应用界面文字需同步维护[八种语言](./frontend.md#国际化)，保留插值变量。手册的中文源文件在 `docs-site/docs/`，英文版在 `docs-site/i18n/en/docusaurus-plugin-content-docs/current/`。两边文件路径对应，新增页面还要登记到 `docs-site/sidebars.ts`。验证步骤见[文档站开发](./setup.md#开发文档站)。

## 连接编辑一致性

连接编辑器与资产批量编辑器必须保持同一套字段表面。新增、删除或重命名连接设置时：

- 在连接编辑器所属分区中加入该字段；
- 为批量编辑器提供同名、同分区、同“新建连接默认值”的行；
- 保持 `BATCH_FIELDS_BY_SECTION` 完备；某个批量字段无法在任何协议分区中渲染，就是一致性缺陷；
- 运行 `zzclawterm-desktop` 中的 `editor_surface_parity` 测试，它会校验字段覆盖、分区可达性，以及“恢复默认”写入的值与新建连接一致。

各协议的编辑分区只组合共享的 `editor_surface` 原语，不要自绘控件外壳；也不要为了塞进字段而把某套控件布局复制到批量分区。

## 依赖与数据兼容性

修改[依赖补丁](./setup.md#维护依赖)时，说明 fork、分支、更新前后的修订号及测试结果。存储、凭据、备份或同步修改应明确兼容范围，验证历史格式、错误输入与失败恢复。不要提交真实凭据、验证码或未脱敏的终端内容。

贡献代码遵循项目的 [Apache License 2.0](https://github.com/jackfahdin/ZzClawTerm/blob/master/LICENSE)。
