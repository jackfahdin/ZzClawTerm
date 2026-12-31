# Development setup

The desktop app needs Git, [rustup](https://rustup.rs/) and a native toolchain. Inside the repository, rustup selects the compiler pinned in [rust-toolchain.toml](https://github.com/jackfahdin/ZzClawTerm/blob/master/rust-toolchain.toml). Node.js and pnpm are only required for the documentation site.

## Install platform dependencies

- **Windows:** In Visual Studio Installer, select Desktop development with C++, MSVC, the Windows SDK and C++ ATL for the target architecture. Native RDP imports the system `mstscax.dll` type library and links `atls.lib`. If the build script fails, look for the first `cl.exe` error in the preceding output.
- **macOS:** Install Xcode and the command line tools (`xcode-select --install`). Make sure a macOS SDK is available. GPUI uses Metal.
- **Linux:** Use an X11 or Wayland session with a Vulkan driver and the desktop development libraries. This Ubuntu example follows the [CI package list](https://github.com/jackfahdin/ZzClawTerm/blob/master/scripts/ci/install-linux-deps.sh).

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

## Clone and run

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
rustup show active-toolchain
cargo run --locked -p zzclawterm-app --bin zzclawterm
```

The first build fetches pinned Git dependencies. For a release binary run `cargo build --release --locked -p zzclawterm-app --bin zzclawterm`. Look in `target/release/` for the executable (`.exe` on Windows).

## Verify changes

```bash
cargo check --locked -p zzclawterm-app
cargo test --locked -p zzclawterm-core
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Replace `zzclawterm-core` with the crate you changed. For the workspace use `cargo test --workspace --locked --no-fail-fast`. To reproduce the CI split, install nextest as pinned in the [Rust test workflow](https://github.com/jackfahdin/ZzClawTerm/blob/master/.github/workflows/rust-tests.yml) and run `python3 scripts/ci/test_rust.py --suite full`. Check how many tests matched your filter. Verify platform behavior on the affected OS.

## Debug native components

Install components through **Plugins**. To work on a helper, build and test it in the [plugins repository’s native workspace](https://github.com/jackfahdinfork/zzclawterm-plugins/tree/zzclawterm/native). For debugging, place the helper and its runtime libraries next to the app or point `ZZCLAWTERM_RDP_HELPER`, `ZZCLAWTERM_VNC_HELPER`, `ZZCLAWTERM_SPICE_HELPER`, `ZZCLAWTERM_ANDROID_HELPER`, `ZZCLAWTERM_MTP_HELPER`, `ZZCLAWTERM_BROWSER_HELPER` or `ZZCLAWTERM_X11_HELPER` to the executable.

The host pins the shared protocol by Git revision. Components ship and update independently. See [native components](https://github.com/jackfahdin/ZzClawTerm/blob/master/NATIVE_COMPONENTS.md) for index and offline package verification.

## Package and release

Pushing a `v` tag matching the workspace version triggers publication. For a signed rehearsal set `source_ref`, `verify_release=true` and `upload_release=false` in the Release workflow. The [release runbook](https://github.com/jackfahdin/ZzClawTerm/blob/master/scripts/release/README.md) covers packages, tooling and recovery.

Source distributors can set `ZZCLAWTERM_PACKAGE_MANAGER` (for example, `nix`) at compile time to take ownership of updates. This disables startup checks and hides the built-in update entry. Leave it unset for normal development.

## Develop the documentation site

Use Python 3.12, Node.js 22.13 or newer and the pnpm version pinned in [package.json](https://github.com/jackfahdin/ZzClawTerm/blob/master/docs-site/package.json). Run from the repository root:

```bash
python3 scripts/ci/check_docs_translations.py
pnpm --dir docs-site install --frozen-lockfile
pnpm --dir docs-site typecheck
pnpm --dir docs-site build
```

Run `pnpm --dir docs-site start:zh` or `start:en` to preview one language. The `Documentation site` job checks page pairs, heading counts and sidebar coverage, then builds both locales with link and anchor checks. Keep the `.md` suffix in relative links so readers can also use them on GitHub.

## Maintain dependencies

Keep separate patches on the `zzclawterm` branches of [jackfahdinfork](https://github.com/jackfahdinfork). Record the base and validation results. Save the previous baseline, rebase the remaining patches onto the new upstream version, verify and push, then update the consumer’s Git revision and lockfile. Copies in `temp/vendor/` are read-only references and are never compiled.
