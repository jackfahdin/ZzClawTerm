# 开发环境搭建

编译桌面应用需要 Git、[rustup](https://rustup.rs/) 和所在平台的原生工具链。进入仓库后，rustup 按 [rust-toolchain.toml](https://github.com/jackfahdin/ZzClawTerm/blob/master/rust-toolchain.toml) 选择编译器。只有开发文档站时才需要 Node.js 和 pnpm。

## 安装平台依赖

- **Windows**：在 Visual Studio Installer 中安装「使用 C++ 的桌面开发」，勾选 MSVC、Windows SDK 和与目标架构匹配的 C++ ATL。原生 RDP 要导入系统 `mstscax.dll` 类型库并链接 `atls.lib`。遇到构建脚本失败时，在前面的编译输出中找第一条 `cl.exe` 错误。
- **macOS**：安装 Xcode 和命令行工具（`xcode-select --install`），确认可用的 macOS SDK。GPUI 使用 Metal。
- **Linux**：需要 X11 或 Wayland 会话、Vulkan 驱动和桌面开发库。下面是 [CI 依赖清单](https://github.com/jackfahdin/ZzClawTerm/blob/master/scripts/ci/install-linux-deps.sh) 对应的 Ubuntu 示例。

```bash
sudo apt update
sudo apt install \
  build-essential clang lld cmake \
  ninja-build libgtest-dev libprotobuf-dev protobuf-compiler \
  libusb-1.0-0-dev zlib1g-dev libbrotli-dev liblz4-dev \
  libpcre2-dev libclang-dev libgtk-3-dev libasound2-dev \
  libdbus-1-dev libfontconfig1-dev libfreetype6-dev libssl-dev \
  libudev-dev libwayland-dev libx11-dev libx11-xcb-dev \
  libxcb-cursor-dev libxcb-icccm4-dev libxcb-image0-dev libxcb-keysyms1-dev \
  libxcb-randr0-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxcb-xinerama0-dev libxkbcommon-dev libxkbcommon-x11-dev libzstd-dev \
  libvulkan1 mesa-vulkan-drivers pkg-config
```

## 获取源码并运行

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
rustup show active-toolchain
cargo run --locked -p zzclawterm-app --bin zzclawterm
```

首次编译会拉取固定版本的 Git 依赖。发布模式使用 `cargo build --release --locked -p zzclawterm-app --bin zzclawterm`，程序位于 `target/release/`。Windows 的程序带 `.exe` 后缀。

## 验证修改

```bash
cargo check --locked -p zzclawterm-app
cargo test --locked -p zzclawterm-core
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

把 `zzclawterm-core` 换成改动所属的 crate。完整测试可运行 `cargo test --workspace --locked --no-fail-fast`。复现 CI 分组时，按 [Rust 测试工作流](https://github.com/jackfahdin/ZzClawTerm/blob/master/.github/workflows/rust-tests.yml) 安装 nextest，再运行 `python3 scripts/ci/test_rust.py --suite full`。检查筛选后实际执行的测试数；平台相关改动还应在对应系统验证。

## 调试原生组件

在应用的「插件」中安装所需组件即可使用。若要改助手，进入 [插件仓库的 native 工作区](https://github.com/jackfahdinfork/zzclawterm-plugins/tree/zzclawterm/native) 构建和测试。调试时可以将助手及其运行库放在应用旁，或通过 `ZZCLAWTERM_RDP_HELPER`、`ZZCLAWTERM_VNC_HELPER`、`ZZCLAWTERM_SPICE_HELPER`、`ZZCLAWTERM_ANDROID_HELPER`、`ZZCLAWTERM_MTP_HELPER`、`ZZCLAWTERM_BROWSER_HELPER` 或 `ZZCLAWTERM_X11_HELPER` 指定相应程序。

主仓只锁定共享协议的 Git 提交。组件独立发布和更新，离线包和索引的验证方式见[原生组件说明](https://github.com/jackfahdin/ZzClawTerm/blob/master/NATIVE_COMPONENTS.md)。

## 打包与发布

推送与工作区版本匹配的 `v` 标签会触发发布。若只做签名演练，请在 Release 工作流中指定 `source_ref`，设置 `verify_release=true`、`upload_release=false`。[发布手册](https://github.com/jackfahdin/ZzClawTerm/blob/master/scripts/release/README.md) 列出安装包、工具和失败恢复步骤。

源码打包者可在编译时设置 `ZZCLAWTERM_PACKAGE_MANAGER`（例如 `nix`），声明由外部渠道负责更新。应用会跳过启动检查，隐藏内置更新入口。日常开发请保持未设置。

## 开发文档站

使用 Python 3.12、Node.js 22.13 或更高版本和 [package.json](https://github.com/jackfahdin/ZzClawTerm/blob/master/docs-site/package.json) 指定的 pnpm。从仓库根目录运行：

```bash
python3 scripts/ci/check_docs_translations.py
pnpm --dir docs-site install --frozen-lockfile
pnpm --dir docs-site typecheck
pnpm --dir docs-site build
```

使用 `pnpm --dir docs-site start:zh` 或 `start:en` 预览对应语言。`Documentation site` 会核对双语页面、标题数量和侧栏，构建时检查链接及锚点。手册中的相对链接保留 `.md`，方便直接在 GitHub 阅读。

## 维护依赖

依赖补丁在 [jackfahdinfork](https://github.com/jackfahdinfork) 各仓库的 `zzclawterm` 分支维护。按功能拆分提交，记录基线和验证结果。更新时先保留旧基线，再将仍需要的补丁逐个变基到新版本，验证并推送后更新使用方的 Git revision 和锁文件。`temp/vendor/` 是只读参考副本，不参与编译。
