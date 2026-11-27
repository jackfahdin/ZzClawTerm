# Development Setup

The ZzClawTerm application is a Cargo workspace. Node.js and pnpm are only required for the Docusaurus documentation site in this repository.

## Application prerequisites

### Rust and Git

Install the latest stable Rust toolchain:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Windows users can install from [rustup.rs](https://rustup.rs/). Every platform also needs Git and its native compiler toolchain.

### Platform dependencies

#### Windows

Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload.

#### macOS

Install Xcode and its command-line tools:

```bash
xcode-select --install
```

GPUI uses Metal on macOS, so a working macOS SDK is required.

#### Linux (Ubuntu / Debian)

Install Rust crate build tools, font/window-system development libraries, and the Vulkan loader:

```bash
sudo apt update
sudo apt install build-essential clang pkg-config cmake \
  libfontconfig1-dev libfreetype6-dev libssl-dev libudev-dev \
  libwayland-dev libx11-dev libx11-xcb-dev \
  libxcb-cursor-dev libxcb-icccm4-dev libxcb-image0-dev \
  libxcb-keysyms1-dev libxcb-randr0-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxcb-xinerama0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libzstd-dev \
  libvulkan1 mesa-vulkan-drivers
```

Running the desktop application also requires a working Vulkan driver and an X11 or Wayland session.

## Clone the repository

```bash
git clone https://github.com/jackfahdin/ZzClawTerm.git
cd ZzClawTerm
```

Cargo manages all application dependencies. The Node.js dependencies in this repository belong to `docs-site` only.

## Run the application

```bash
cargo run -p zzclawterm-app --bin zzclawterm
```

The first build compiles GPUI and every dependency, so it takes noticeably longer than subsequent incremental builds.

### RDP / VNC need their helpers built first

RDP and VNC each run in a separate helper process that the application resolves beside its own executable. The command above **only builds the application**, so both protocols fail with `HelperMissing`. Build the helpers first:

```bash
cargo build -p zzclawterm-rdp-helper -p zzclawterm-vnc-helper
```

A bare `cargo build` builds the application and both helpers because they are the workspace `default-members`. `cargo check` checks all three too, but does not produce helper executables that the application can launch. If you use a custom `CARGO_TARGET_DIR`, `--target`, or profile, keep the helpers in the same directory as the application.

`ZZCLAWTERM_RDP_HELPER` and `ZZCLAWTERM_VNC_HELPER` override the lookup with an explicit path, which is handy for pointing at binaries in another target directory.

## Common checks

Prefer locked checks scoped to the affected crate while iterating:

```bash
cargo check -p <crate-name> --locked
cargo test -p <crate-name> --locked
```

Rust CI runs fmt and clippy on Linux, then runs workspace tests independently on Linux x64, macOS arm64, and Windows x64. The exact commands are:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked
cargo test --workspace --locked --no-fail-fast
```

The separate Linux Python packaging-test job runs:

```bash
python -m unittest scripts.tests.test_check_release_assets scripts.tests.test_package_native scripts.tests.test_verify_native_package scripts.tests.test_generate_release_metadata
```

The non-ignored RDP/VNC helper lifecycle integration tests are covered automatically by workspace tests, including handshake, normal exit, and crash/hang reaping. They can also be run directly:

```bash
cargo test -p zzclawterm-rdp-helper --test lifecycle --locked
cargo test -p zzclawterm-vnc-helper --test lifecycle --locked
```

These lifecycle tests launch real helper executables but do not connect to real RDP/VNC servers, so they do not replace manual protocol interoperability, framebuffer, clipboard, or input-path acceptance. `cargo fmt --all` writes formatting changes; use it only when you intend to apply them.

## Release-profile build

```bash
cargo build -p zzclawterm-app --bin zzclawterm --release --locked
```

The native binary is written to `target/release/zzclawterm`, or `target/release/zzclawterm.exe` on Windows. This command builds only the application binary — neither the helpers nor any installer.

Release packages come from `scripts/release/package_native.py`. It builds the application and both helpers with locked dependencies, puts the helpers next to the application, and produces native installers and portable packages. When you add a helper, its `HELPER_BINS` list must be updated too.

Windows x64 packages also carry a slim ZzXsrv build as their X server: before packaging, CI downloads the portable archive whose version and sha256 are pinned through `scripts/ci/install-vcxsrv.ps1`, unpacks it, and hands the tree to the packaging script through `ZZCLAWTERM_VCXSRV_DIST`, so the package contains `vcxsrv/` with `vcxsrv.exe` and the GPLv3 `NOTICE.txt`. When no distribution is available the build continues without an X server; Windows arm64 packages ship without one by design.

### Six release targets

| Platform | Rust target | Artifacts |
| --- | --- | --- |
| macOS arm64 | `aarch64-apple-darwin` | `.dmg`, `.app.tar.gz` |
| macOS x64 | `x86_64-apple-darwin` | `.dmg`, `.app.tar.gz` |
| Linux x64 | `x86_64-unknown-linux-gnu` | `.AppImage`, `.deb`, `.rpm` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `.AppImage`, `.deb`, `.rpm` |
| Windows x64 | `x86_64-pc-windows-msvc` | `_portable.zip`, `-setup.exe` |
| Windows arm64 | `aarch64-pc-windows-msvc` | `_portable.zip`, `-setup.exe` |

Both the version-tag release and the daily snapshot call the reusable workflow `.github/workflows/build-native.yml`. The six-target matrix starts packaging and package verification only after workspace tests, packaging unit tests, actionlint, fmt, Clippy, architecture checks, and the documentation build pass. Every matrix leg runs:

```bash
python scripts/release/package_native.py "${TARGET}"
python scripts/release/verify_native_package.py --target "${TARGET}" --version "${VERSION}" --dist dist
```

Before publication, `scripts/ci/check_release_assets.py` also rejects missing or extra artifacts in the combined six-target asset set.

`ZZCLAWTERM_ARTIFACT_VERSION` changes only the version segment in artifact names;
package metadata still uses the workspace SemVer. This interface is reserved for
local manual verification; every published pipeline uses the workspace version as
the name segment, because the updater derives artifact filenames from the version
recorded in the manifest:

```bash
ZZCLAWTERM_ARTIFACT_VERSION=continuous-build \
  python scripts/release/package_native.py "${TARGET}"
python scripts/release/verify_native_package.py \
  --target "${TARGET}" --version "${VERSION}" \
  --artifact-version continuous-build --dist dist
```

### External package manager builds

Packagers that build from source (nixpkgs and similar) can declare that they own
the update channel by setting `ZZCLAWTERM_PACKAGE_MANAGER` at build time:

```bash
ZZCLAWTERM_PACKAGE_MANAGER=nix cargo build -p zzclawterm-app --release --locked
```

The value is baked into the binary at compile time: the application skips the
startup silent update check, hides the in-app update entries in the title bar and
tray, and reports the package manager name in the About dialog's support
information. Leaving it unset keeps the ordinary build behaviour; development
builds should not set it. Cargo rebuilds the affected crates when the variable
changes, so no build script is required.

The variable only applies to packages built from source. AUR and the Homebrew
cask repack the published `.deb` / `.dmg` artifacts, so the application still
owns their updates and they must not set it.

After validation, a version tag stages the GitHub Release as a draft, uploads every asset and compares each remote asset's size and sha256 digest against the local file through `scripts/ci/verify_remote_assets.py` before publishing (a prerelease version is flagged as such and never takes over `releases/latest`); rerunning the same tag restages the release, replaces its old assets, and republishes it after verification. The website reads `downloads.json`; signed `latest.json` is the update manifest an installed application reads. GitCode receives the tag and attachments only after GitHub publication succeeds. `Continuous Build` checks master daily at 00:00 (UTC+8) and skips rebuilding only when the current commit's snapshot was verified (it can also be dispatched manually). It records completion after replacing and verifying the remote assets, so a failed replacement is retried on the next scheduled run. An existing snapshot briefly becomes a draft and is republished to refresh its date in GitHub's release list while remaining a prerelease. When the workspace version carries a prerelease suffix it also signs and publishes `latest.json` and `downloads.json` as the preview channel manifest at `releases/download/continuous-build/latest.json`, while a stable-looking version skips the manifest because stable clients only read the stable channel.

Stable builds offer Auto, GitCode, and GitHub update sources. Auto checks GitCode's fixed `update-stable/latest.json` attachment first, then briefly compares the GitHub version and uses GitHub if GitCode is unavailable or behind. The fixed manifest advances only after the current GitHub latest stable release's required update attachments and version manifest have synced to GitCode. Package signatures remain verified with minisign. Preview builds continue using GitHub `continuous-build` until those snapshots are mirrored to GitCode.

The Release workflow requires the Tauri updater signing secrets; `ZZCLAWTERM_GITHUB_GIST_CLIENT_ID` and the `GITCODE_*` mirror configuration are optional, and the corresponding features are skipped when unset. See the release section of `BUILDING.md` for details, and [Update signing keys and rotation](./update-signing.md) for what the signing key protects, where it lives, and how to rotate it.

### Native tools and the manual-acceptance boundary

Native packaging depends on target-platform tools: Windows uses Inno Setup 7 (installer verification performs a real silent install); macOS uses `codesign` and `hdiutil`; Linux uses tools such as `appimagetool`, `dpkg-shlibdeps`, `dpkg-deb`, `rpmbuild`, and `rpm`/`rpm2cpio`. Running only the Python packaging unit tests on a machine without those tools is therefore not a native package build.

Automated verification checks the artifact set, archive paths, application and helper presence, binary architecture, version, and package metadata. It does not prove that the GUI launches, and does not cover real install/upgrade/uninstall flows, shortcuts or `zzclawterm:` URL-handler invocation, signing/notarization and Gatekeeper/SmartScreen trust, real RDP/VNC sessions, or GPU, IME, PTY, clipboard, and window lifecycle behavior. Release candidates must be accepted manually on the corresponding target OS, with the actual platform and results recorded truthfully.

## Selective CI jobs

The Rust and Docs workflows start with a lightweight `orchestrate` job that tests the selection rules. PRs compare the base SHA with the tested merge commit; pushes compare before/after; Merge Queue compares base_sha/head_sha. It selects the union of jobs required by all changed paths and explains its choices in the Actions Job Summary. Ordinary Rust changes still run the existing lint and Linux, macOS, and Windows workspace tests; application translation JSON keeps those checks too.

The four tmux compatibility jobs run when transport, terminal, core, the plugin API, the MCP protocol, or shared build/CI configuration changes. The Plugin SDK job follows plugin examples, scripts, and related crates; Python and workflow checks have their own path rules. Documentation-site or root Markdown changes select documentation validation; pure Rust changes skip the documentation build. Shared build configuration and unclassified paths enable the full suite.

Add the `run-tmux` label to a PR to force the full tmux matrix; later commits continue to run it while the label remains. Label events also rerun the other checks selected for that PR's paths, rather than reporting only tmux results. Pushes to `main` or `migration/gpui` and Merge Queue also select jobs by changes; manual runs execute the full suite. Full regular CI runs on main every Sunday at 03:00 Asia/Shanghai (UTC cron `0 19 * * 6`). The focal Docker build runs only through Release or manual dispatch.

Unclassified paths, new crates, Cargo manifests/lockfiles, and shared build configuration enable all jobs. Missing comparison revisions or a failed Git diff also fall back to the full suite. A selection-script exception or failing regression test fails `Rust gate`. When adding a workspace crate or changing a related crate's dependencies, update the registration and dependency sets in `scripts/ci/select_rust_jobs.py`; manifest checks guard against missing coverage.

`Rust gate` and `Docs gate` remain the unified Required Checks and support Merge Queue. Gates always aggregate dependency results: success and conditional skips pass, while failure or cancellation fails.

Regular CI and packaging share Rust 1.99.1 pinned in the root `rust-toolchain.toml`. `python scripts/ci/test_scripts.py` discovers script regressions automatically. Windows resource, WiX and diagnostic native tests use `--suite windows-resources`, `--suite windows-msi` and `--suite diagnostic`; a selected suite fails if required tools are missing. Job Summary records skipped test counts.

Release and Snapshot share six-platform packaging. Provenance binds actual source, target/variant, compiler, lockfile, build configuration and package hashes. `release_provenance.py verify --legacy` supports old records; new publication requires complete v2 provenance and compatibility packages, otherwise all packages must be rebuilt. Gitee, AUR and Homebrew share structured publication receipts and support independent retries. See the [Release tooling runbook](https://github.com/nyakang/zzclawterm/blob/main/scripts/release/README.md) for recovery.

Stable releases, prereleases and signed rehearsals with `verify_release=true` all include glibc 2.31; ordinary Linux packages retain a glibc 2.35 baseline. Download `_linux_x64_glibc231.tar.gz` or `.deb` from the corresponding GitHub Release assets and verify `SHA256SUMS`. Compatibility packages continue to require manual upgrades and leave existing updater channels intact. Continuous Build produces the six native platform packages by default and retains fixed `continuous-build` download links. Windows installers use Inno Setup.

## Documentation development

When editing `docs-site`, also install Node.js 22.13+ and [pnpm](https://pnpm.io/). Docusaurus itself only needs Node 18+, but the pnpm version this repository pins imports `node:sqlite` and crashes outright on anything older. The `packageManager` field in `docs-site/package.json` pins that pnpm version, and corepack picks it up automatically.

```bash
pnpm --dir docs-site install --frozen-lockfile
pnpm --dir docs-site start:zh
```

Start the English documentation server with:

```bash
pnpm --dir docs-site start:en
```

The exact documentation CI commands are:

```bash
python3 scripts/ci/check_docs_translations.py
pnpm --dir docs-site install --frozen-lockfile
pnpm --dir docs-site build
```

The build checks pages and sidebars for every locale and reports Markdown-link problems according to the site configuration. The translation script verifies that every page exists in both locales, that both copies have the same heading count (which catches a whole section going untranslated), that every page is referenced from `sidebars.ts`, and that no authoring notes were left in the published text. The `Documentation site` CI job runs the script before installing locked dependencies and building every locale.

Note that the script compares heading counts, not translated wording.

## Changing third-party dependencies

The third-party dependencies ZzClawTerm patches are **not vendored into this repository**. All ten are patch series on forks under [github.com/jackfahdin](https://github.com/jackfahdin) on branch `zzclawterm` (forked from the original series under [github.com/nyakang](https://github.com/nyakang)), consumed by Cargo from GitHub at revisions pinned in the root `Cargo.toml`: `alacritty`, `gpui-kit`, `IronRDP`, `portable-pty`, `russh`, `russh-sftp`, `sspi-rs`, `vnc-rs`, `zed` (`gpui`), and `zmodem2`. [gitcode.com/JackfahdinImport](https://gitcode.com/JackfahdinImport) is only a mirror for faster access in mainland China.

The workflow is: commit to the fork branch, push, then bump the pinned revision in the root `Cargo.toml`. Keep the patch series split by concern rather than squashed, and record the reason and the validation performed on the patch commit and in that branch's `ZZCLAWTERM.md`. Prefer rebasing an existing series onto a newer upstream revision over accumulating snapshots.

`temp/vendor/` holds read-only local copies of those sources, kept only so they can be read locally. **Nothing there is compiled — editing it has no effect on the build and produces no error.**

## Development conventions

- Read the root `AGENTS.md` and `CONTRIBUTING.md` first.
- UI state and views live in `zzclawterm-desktop`; shared controls live in `zzclawterm-ui`.
- Transport, terminal, and core crates stay independent of GPUI.
- New UI text updates both locale files under `crates/zzclawterm-i18n/locales/`.
- Never use real credentials in tests, logs, or diagnostic data.

## GPUI main-branch cutover

The GPUI cutover candidate is submitted from `cutover/gpui` to `main`. Keep `migration/gpui` during the transition and archive the former Tauri main branch at `archive/tauri-v1`. Subsequent development and stable publishing move to `main` only after the cutover PR merges.

The candidate version `2.0.0` does not mean it has been published. Maintainers run Release with `verify_release=true`, `upload_release=false`, and a fixed `source_ref` for a signed rehearsal. See `scripts/release/GPUI_CUTOVER.md` in the repository for gates, evidence, and recovery steps, and the [migration guide](../getting-started/migration-v2) for user upgrades.

## Native component development and releases

Release packages use a slim layout. The Plugins panel installs helpers and private runtime libraries for SPICE, RDP Builtin, VNC, and Android on demand. Debug builds also support helpers beside the application executable and explicit paths through `ZZCLAWTERM_SPICE_HELPER`, `ZZCLAWTERM_RDP_HELPER`, `ZZCLAWTERM_VNC_HELPER`, and `ZZCLAWTERM_ANDROID_HELPER`. Build each helper together with its adjacent runtime libraries.

Components must support the application's version and target platform. Android, RDP, VNC, and SPICE helpers are built, tested, and released in the independent `nyakang/nyaterm-plugins` repository. This repository shares the IPC contract through `zzclawterm-native-protocol`, pinned to an exact revision in the root `Cargo.toml`. Component releases use that repository's protected signing pipeline and signed `native/v1/index.json`. Component updates are manual, and compatible installed versions survive application upgrades.
