# Release tooling

## Tag builds

Push a tag matching the Cargo workspace version (for example `v0.3.0`) to
build and publish on GitHub-hosted runners. The workflow checks the tag SHA,
keeps existing draft notes or creates a draft titled with the tag. Notes come
from `scripts/release/notes/<tag>.md` (e.g. `v0.3.0.md`) or the commit history since the last
stable tag. Publication requires passing tests, provenance, signatures,
metadata and asset readback. Only stable tags become Latest.

Manual Release builds do not publish by default. The Gist OAuth client ID
is optional; leaving it unset disables Gist device login only. Signing uses
`TAURI_SIGNING_PRIVATE_KEY_B64` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
Use `self_hosted_linux=true` only for a manual run with configured runners:
Ubuntu 22.04, labels `zzclawterm-x64` and `zzclawterm-arm64`, passwordless
sudo, and Docker on x64. Tag builds do not require those machines.

## Package matrix

The [Release workflow](../../.github/workflows/release.yml) freezes one commit.
All filenames use the Cargo workspace version. Each row builds both x64 and
ARM64. The two Linux variants use the same Rust targets but different builders.

| Platform | Target suffix | Files per architecture |
| --- | --- | --- |
| Windows | `pc-windows-msvc` | `-setup.exe`, `_portable.zip`, `.msi` (stable only) |
| macOS | `apple-darwin` | `.dmg`, `.app.tar.gz` (updater) |
| Linux glibc 2.35 | `unknown-linux-gnu` | `.AppImage`, `.deb`, `.rpm` |
| Linux glibc 2.31 | `unknown-linux-gnu` | `_glibc231.deb`, `_glibc231.tar.gz` |

Stable releases have 20 packages, prereleases 18. The three additional files
are `SHA256SUMS`, `downloads.json` and `latest.json`. Only the main application
and MCP ship as application executables. Install the optional
[native components](../../NATIVE_COMPONENTS.md) separately.

With the native packaging tools from the [build workflow](../../.github/workflows/native-package.yml)
installed, set `TARGET` to a Rust target such as `x86_64-unknown-linux-gnu` and
`VERSION` to the workspace version without `v`. Run from the repository root:

```sh
python3 scripts/release/package_native.py "$TARGET"
python3 scripts/release/verify_native_package.py --target "$TARGET" --version "$VERSION" --dist dist
```

For the full inventory, collect the unsigned packages from all eight builds
in an empty `dist-release/`, without metadata, and run
`python3 scripts/ci/check_release_assets.py --version "$VERSION" --include-focal`.

## Release size and diagnostics

Ordinary release builds disable cross-crate LTO (`lto = false`) and use
optimization level 3 and symbol stripping for the application and MCP on all
desktop platforms. Codegen units default to
one, with a package override of 16 for `zzclawterm-app` to allow parallel code
generation. Its dependencies and MCP retain the default of one.
Linux Focal builds inherit the same release profile.
Development builds and separately released native components are unaffected.
Build time, peak memory and binary size with this profile still require
measurement, including in the Focal builder. With `lto = false`, Cargo can still
perform local Thin LTO within crates that use multiple codegen units.

Panic unwinding remains enabled: executor and plugin workers rely on catching
panics. A stripped release still records the panic message and source location,
but its backtrace can contain addresses without function names. For a local
diagnostic build, override the release profile before building:

```sh
CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=2 \
  cargo build --release --locked -p zzclawterm-app --bin zzclawterm
```

In PowerShell, set `$env:CARGO_PROFILE_RELEASE_STRIP = 'none'` and
`$env:CARGO_PROFILE_RELEASE_DEBUG = '2'` before running the same Cargo command.
Keep matching debug files alongside the diagnostic executable where applicable.
On Windows, prefer the diagnostic builder below, which validates the packaged
PDBs. Diagnostic overrides increase binary or symbol-file sizes and must not be
set in ordinary release jobs. This does not add a release-symbol archive; a
separately rebuilt diagnostic executable cannot symbolize an older release's
addresses reliably.

## Windows crash diagnostic builds

Run from an x64 MSVC developer shell on Windows, with Python 3.11+, Git, and
the selected compiler installed:

```powershell
rustup toolchain install 1.100.1 --profile minimal --component rustfmt
python scripts/release/package_diagnostic.py --source-ref HEAD --toolchain 1.100.1 --id local-crash-test
```

The manual `Windows Diagnostic` workflow runs the same command and retains its
outputs as an Actions artifact; it does not publish a release or post messages.
`--prepare-only` prepares the source and patch without compiling; `--resume`
continues the same ID/ref/toolchain after preparation or a failed compilation,
provided the recorded sources, compiler and lockfile still match.

The builder checks out the exact application revision in
`target/diagnostic-build/<id>/source`. It adds a narrowly scoped diagnostic
overlay there, leaving ordinary builds and release packaging untouched. Unknown
source layouts fail before applying any edits. The original dependency revisions,
lockfile and version remain frozen. The default ref is HEAD. The selected
revision must include the shared Windows portable JSON contract; the diagnostic
builder packages exactly the helpers listed in that contract.

Release optimization is retained, with full debuginfo and no symbol stripping for
the application and dependencies. Every Rust executable ships with its matching
PDB. The builder runs an intentional, caught panic in a relocated copy of the
actual GUI executable while hiding the build-directory PDB. Packaging succeeds
only if its panic report resolves the named probe function and a source line.
This self-test exits before opening a database, acquiring the app instance or
starting GPUI. It does not reproduce or claim to fix the reported crash.

Diagnostic breadcrumbs track asset saving, editor closing, session startup,
PTY creation, shell spawning, layout, text shaping and painting. Callbacks only
update bounded process-wide atomic counters, first/last sequence numbers and
numeric font/cell/scale values. They do not capture names, paths, terminal text,
commands, credentials or keys, and do not perform render-path disk I/O. The
existing synchronous panic hook writes these values before resolving symbols.
Concurrent snapshots are best effort; sequence numbers establish instrumentation
order, not wall-clock timestamps or per-session attribution.

Outputs under `dist/diagnostic-<id>/` include the portable ZIP and SHA-256,
`build-info.json`, the exact `diagnostic.patch`, and `symbol-self-test.log`.
The manifest records the compiler, source SHA, patch SHA-256, lockfile SHA-256,
and packaged file hashes. Send the ZIP to the reporter, who should extract it
into a fresh writable directory, retain all PDB/ConPTY/helper files, and return
new `data/crashes/panic-*.log`, corresponding `data/logs/*.jsonl`, the build
manifest and reproduction steps. Panic reports are not part of the ordinary
diagnostic export. If clean settings do not reproduce, compare font/display
settings through the UI. Do not copy an installed database or keys into this
portable build, and do not request the entire `data` directory.

Validation:

```powershell
python -m unittest scripts.tests.test_package_diagnostic -v
```

## Linux desktop integration

Linux packages stage the original 32/64/128/256/512 pixel icons with 0644
permissions and traversable 0755 directories, independent of checkout modes or
the builder's umask. Debian packages use `dpkg-deb --root-owner-group`; their
`postinst configure` repairs only the installed package's regular icon files.
`StartupWMClass` matches the X11 class (`ZzClawTerm` or `ZzClawTerm Preview`), while
Wayland retains the lowercase desktop ID. See the separate
[focal compatibility builder](../compat/linux-focal/README.md) for glibc 2.31 and
private software OpenGL artifacts.

## Release version

Use Python 3.11 or newer to preview and apply a release version from the repository root:

```sh
python scripts/release/bump_version.py 0.3.4-rc.1 --dry-run
python scripts/release/bump_version.py 0.3.4-rc.1
git diff -- Cargo.toml Cargo.lock

# Update and commit the release version in one step:
python scripts/release/bump_version.py 0.3.4-rc.1 --commit

# Preview both the edits and the commit message:
python scripts/release/bump_version.py 0.3.4-rc.1 --commit --dry-run
```

Stable versions such as `0.3.4` and a leading `v` are also accepted. The script
validates SemVer and both files before writing. It preserves comments and line
endings and works without invoking Cargo, accessing the network, or updating
dependency resolutions. Repeating the same version is a no-op.

`--commit` creates `chore(release): bump version to <version>` containing only
`Cargo.toml` and `Cargo.lock`. Unrelated staged and unstaged changes are preserved.
Both version files must be tracked and clean before running this option, so
existing manifest or dependency edits cannot accidentally enter the release
commit. A branch, valid Git identity, and no conflicts or unfinished Git
operations are required. These checks run before editing files. If a commit
hook or Git commit fails, the version edits remain for review and manual commit.
An unchanged version creates no commit.

The script updates `[workspace.package].version` in the root `Cargo.toml` and the
local packages in `Cargo.lock` whose manifests use `version.workspace = true`.
Those member manifests need no edits. Application version strings use
`CARGO_PKG_VERSION`; native packaging reads the workspace version and generates
platform version metadata and release manifests automatically.

Windows application and installer numeric versions use four 16-bit components:
`major.minor.patch.revision`. The revision is the final prerelease identifier if
it is numeric, otherwise zero: `0.3.4-rc.9` becomes `0.3.4.9`, while `0.3.4`
and `0.3.4-beta` become `0.3.4.0`. Build metadata is ignored for numeric versions.
Components above 65535 fail the Windows build or packaging rather than truncate.
The application's product version retains the full Cargo SemVer string.

Other version values have separate meanings and remain unchanged:

- `zzclawterm-otp`, `zzclawterm-plugin-api`, and plugin guest packages have independent
  package versions.
- Plugin `host_version` constraints record the minimum compatible host release;
  example manifests, documentation, and compatibility fixtures retain that floor.
- The docs site's `package.json` and the pinned ConPTY package have independent
  versions.

Commit the version changes before creating the matching `v<version>` release
tag. The release workflow requires the tag/input version to match the Cargo
workspace version. The script can create a local commit with `--commit`; tags,
pushes, and release publishing remain separate steps.

## Signed rehearsal and reuse

`Release` accepts `verify_release` (default `false`) in both dispatch and reusable
workflow calls. Set it to `true` with `upload_release=false` to build all targets,
verify all six native targets and the glibc 2.31 tar.gz/deb variant, sign updater
payloads, and generate/verify the manifests without publishing. The `release-candidate` Actions artifact retains
packages, manifests, hashes, release notes and per-target source records for 30
days. This is distinct from OS code signing/notarization.

`source_ref` is resolved once to a full SHA. Reusing `source_run_id` requires a
completed run of this repository's Release workflow and complete v2
source/version/target/variant/compiler/lockfile/build-configuration records and
package hashes. Recovery automatically prefers the signed candidate:

- An existing signed `release-candidate` is verified and reused byte for byte,
  without resigning or regenerating manifests. An expired or ambiguous candidate
  fails recovery rather than falling back to raw packages.
- If no candidate exists, all eight `ZzClawTerm-*` and eight `provenance-*` artifacts
  must be present, unexpired and carry GitHub SHA256 digests. The source Preflight
  and all six Rust test jobs must have succeeded. Package jobs may have been
  cancelled after uploading their artifacts. Recovery strictly verifies each
  downloaded archive digest, then the original provenance and package inventory,
  before signing updater payloads and generating a new candidate. It skips Rust
  tests and compilation in the new run.

If an entire platform and its matching record are missing, first try
**Re-run failed jobs**. For partial recovery use `repair_missing=true` with
the original `source_run_id` and full `source_ref`. The source run must match
the frozen commit, with passing preflight and tests and at least one complete
platform. Missing pairs are rebuilt. Partial, duplicate or expired uploads
cannot be reused. The repair record binds rebuilt platforms to the new run.

Supported v1 records remain
readable with `release_provenance.py verify --legacy`, but cannot authorize a
new publication. Reuse is
allowed for signed rehearsals as well as publication; build-only mode does not
accept it. A recovery dispatch can use an updated workflow on `master` while
`source_ref` remains the full original source SHA. The standalone recovery helper
is loaded from the workflow revision into `RUNNER_TEMP`; the frozen checkout and
its build-configuration identity remain unchanged.

Release notes use the full tag as the filename, for example
`scripts/release/notes/v0.3.0.md`. If the file is missing, the release script
summarizes local Git history. Check in the notes before freezing the candidate.

## macOS update archive

The updater and packager share
`crates/zzclawterm-core/src/packaging/macos-bundle.json`. Only the main executable
and MCP are required; missing required binaries produce a package error with
the missing path. Release jobs validate their actual `.app.tar.gz`
through the Rust bundle validator before upload. To repeat this check locally:

```sh
ZZCLAWTERM_TEST_MACOS_ARCHIVE="$PWD/dist/ZzClawTerm_0.3.3_macos_arm64.app.tar.gz" \
  cargo test -p zzclawterm-updater --lib --locked macos_release_archive_validation -- --ignored
```

The test extracts into an isolated temporary directory and does not execute
the packaged binaries. Use a package with the same stable/preview identity as
the source version; verify application replacement and restart on macOS too.
The shared contract prevents same-release packaging drift; changing required
files still needs compatibility checks against already released updaters.

## Windows portable update archive

An in-place manual upgrade must replace the complete program set, including
MCP and `conpty/`. Close the application, back up `data/`, and keep that
directory intact instead of replacing it with the empty one from the ZIP.

Portable packaging and update validation share
`crates/zzclawterm-core/src/packaging/windows-portable.json`. Change this contract
when adding a packaged component. Release jobs test their actual
ZIPs through the Rust extraction and replacement code before uploading them.
To repeat this check locally in PowerShell:

```powershell
$env:ZZCLAWTERM_TEST_PORTABLE_ARCHIVE = (Resolve-Path 'dist/ZzClawTerm_0.3.3_windows_x64_portable.zip').Path
$env:ZZCLAWTERM_TEST_PORTABLE_ARCH = 'x86_64' # 'aarch64' for the ARM64 ZIP
cargo test -p zzclawterm-updater --lib --locked portable_release_archive_round_trip -- --ignored
```

The test operates on isolated temporary directories and does not run the ZIP's
executables. Before release, also verify helper launch, file-lock recovery and
application restart on Windows 10 and Windows 11. If rollback fails, retain the
reported `portable-backup` directory for recovery; it must not be automatically
cleaned or followed by an automatic application restart.

## CI and publication topology

Rust and Docs select jobs for PRs, branch pushes and Merge Queue revisions.
Manual runs and the Sunday 03:00 Asia/Shanghai schedule (`0 19 * * 6` UTC) run
full regular CI. `Rust gate` and `Docs gate` always report. Rust changes retain
Linux x64, macOS arm64 and Windows x64 tests. Rust 1.100.1 is pinned in the root
`rust-toolchain.toml`; frozen diagnostic builds keep their requested compiler.

Rust CI and releases call the same `rust-tests.yml` workflow
at a frozen full source SHA. Releases, manual dispatches, the
weekly schedule and PRs carrying `run-full-tests` run the `full` tier: six jobs
covering desktop/rest separately on Linux, macOS and Windows. Ordinary PRs,
branch pushes and Merge Queue checks select the `fast` tier, which runs full
`rest` + `desktop` on Linux while exercising the OS-sensitive `platform` crate
suite (and native shell/WKWebView/resource probes) on macOS and Windows without
spinning up separate Windows/macOS desktop runners. New release packages wait
for every job in the full six-job matrix to pass; verified candidate recovery
retains its existing provenance and signature gates.
Linux tests use Ubuntu 22.04. Pull requests and tags use hosted runners.
Self-hosted rehearsals run rest tests on `zzclawterm-x64` and desktop tests
natively on `zzclawterm-arm64`, allowing both suites to run on separate machines.
Each test job allows 90 minutes, with separate caches and reports per matrix label.

`python scripts/ci/test_rust.py --suite full` is the local and CI test entry point.
`desktop` and `rest` select the disjoint full-coverage stages; `platform` selects
the non-GPUI OS-sensitive crate subset for fast Windows/macOS runs. Install
cargo-nextest 0.9.152 first. The script sets the CI compilation flags (no dev/test
debug info or incremental builds) and a 16 MiB test stack. Pure in-memory crates
run inside Cargo's single-process test binaries (`rest-fast`), while stateful,
UI, network and subprocess crates run under nextest (`desktop`, `rest`, `platform`).
Process lifecycle fixtures have an additional single-test group. There are no
automatic failure retries. Ordinary tests have a five-minute deadline; encrypted
sync and store tests allow fifteen minutes. Application custom harnesses and all
doctests remain on Cargo, and ACP fixtures retain their explicit test-support feature.
Run as an ordinary user so permission tests exercise the actual OS restrictions.
Do not rebuild into the same target directory while tests are executing.

Test logs, JUnit and stage summaries live under `artifacts/rust-tests/` and
`artifacts/nextest/`; CI uploads them on success or failure for 14 days. Reports
record the source SHA, tool versions, test counts, exit status and durations.
Compilation/discovery failures and unexpectedly empty test suites fail the job.
Existing Windows native shell/resource, SSH lifecycle and tmux jobs remain gates.

For a rehearsal matching the release Linux machines, dispatch `Release` from the
reviewed candidate revision with `source_ref` set to that same full SHA,
`verify_release=true`, `upload_release=false`, and `self_hosted_linux=true`.
The runner choice covers preflight, tests, native packages and focal packages.
A tag still automatically builds, verifies and publishes; rehearsals do not move
tags, alter the existing draft or publish to GitHub. After a rehearsal passes,
the existing `source_run_id` flow can publish the identical signed bytes.

`python scripts/ci/test_scripts.py` discovers script tests. Real Cargo/WiX
integration classes are excluded from this common suite and run explicitly on
Windows using `--suite windows-resources`, `--suite windows-msi` and
`--suite diagnostic`. Selected native suites fail on missing tools, and every
suite records its run/skip/failure counts in Job Summary.

Release runs native packaging and the Linux glibc 2.31 builder, whose ABI audit, helper lifecycle and CPU fallback smoke
must pass. All compatibility packages and their sidecars enter `SHA256SUMS` and
versioned GitHub Release assets.

Starting with ZzClawTerm 0.3.0, application updates use only GitHub Releases
in `jackfahdin/ZzClawTerm`. Stable builds fetch `releases/latest/download/latest.json`.
Preview builds discover published `v<semver-prerelease>` tags containing
`latest.json` through the Releases API, excluding drafts and non-version tags.
Before downloading, the updater reads `releases/download/v<version>/latest.json`
and verifies the selected artifact against the exact versioned GitHub URL and
the signature using `scripts/release/updater-public-key.txt`. CI verifies the
same key. Install 0.3.0 manually when moving from an earlier release.

Publication validates the candidate and reads back each staged GitHub asset.
Existing bytes must match; changed bytes require a new version. Stable and
preview publication jobs have separate non-cancelling locks. Under the lock,
the workflow checks tag identity, release notes, asset inventory and SemVer
progression. After publication, it checks that the release is public in the
expected channel. For stable releases, it also verifies that GitHub Latest
points to the new tag.

## Channel interruption and recovery

Prefer **Re-run failed jobs** on the original Release run. A partial GitHub
upload can resume with the same verified candidate. For a new publication run,
use `source_run_id` from a complete signed rehearsal or an interrupted
publication, and the same frozen `source_ref`. If the run stopped before
candidate creation, the raw recovery requirements above apply.
The source run must have completed; its overall conclusion may be failed or
cancelled. Keep repository build variables unchanged; build configuration
identity is checked during reuse. Keep the existing tag and draft release.

To verify a previous run without publishing, set `SOURCE_SHA` and `RUN_ID`
to the original commit and completed workflow run ID:

```sh
gh workflow run release.yml --ref master \
  -f upload_release=false -f verify_release=true \
  -f source_run_id="$RUN_ID" -f source_ref="$SOURCE_SHA"
```

For publication set `upload_release=true` and provide the matching `version`.
Do not omit `source_ref` after updating `master`: it must still match
the original package provenance and, for publication, the existing version tag.

If publication fails after the release becomes public, confirm that the
published assets still match the candidate and that GitHub Latest points to
the correct stable tag. Retry the same candidate to repeat verification.
Publish a new version to correct a faulty public package.
