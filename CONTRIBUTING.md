# Contributing to ZzClawTerm

## Before changing code

Read `AGENTS.md` and the relevant crate-level architecture notes. Keep one
authoritative owner for each piece of state. Do not introduce WebView/Tauri
layers, `#[path]` module aliases, `use super::*`, snapshot-only stores, or direct
database access from GPUI views.

Choose the crate that owns the behavior:

- Pure models, parsing, compatibility formats, and policies belong in
  `zzclawterm-core`.
- Database execution and compatibility readers belong in `zzclawterm-store`.
- PTY, SSH, Telnet, serial and tunnel runtimes belong in `zzclawterm-transport`.
  File operations, SFTP services and transfer policies belong in `zzclawterm-files`.
- Terminal parsing and snapshots belong in `zzclawterm-terminal`; GPUI layout and
  painting belong in `zzclawterm-terminal-gpui`.
- GPUI state, views, and background coordination belong in
  `zzclawterm-desktop`.
- Shared GPUI controls and theme integration belong in `zzclawterm-ui`.

For a change that crosses crates, keep the boundary adapter small and document
which crate owns the resulting state. Do not put filesystem, database, network,
SSH, SFTP, subprocess, or image-decoding work in a render path or a long-running
GPUI update callback.

### Connection editor parity

The connection editor and the asset batch editor must keep the same surface.
When adding, removing, or renaming a connection setting:

- add the field to the connection editor section that owns it;
- give the batch editor a row with the same label, the same section, and the
  same default value used for a new connection;
- keep `BATCH_FIELDS_BY_SECTION` exhaustive; a batch field that no protocol
  section renders is a parity bug;
- run the `editor_surface_parity` tests in `zzclawterm-desktop`, which check field
  coverage, section reachability, and that `Restore default` writes the same
  value a new connection starts with.

Protocol-specific editors compose shared `editor_surface` primitives instead of
painting their own control shells. Do not copy a control layout into a batch
section to make a field fit.

## Local checks

Run focused checks while iterating:

```bash
cargo check -p <crate-name> --locked
cargo test -p <crate-name> --locked
```

Before review, check the whole workspace locally:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
```

For the CI test split, install the nextest version pinned in
[the test workflow](.github/workflows/rust-tests.yml) and run
`python3 scripts/ci/test_rust.py --suite full`. It combines nextest with Cargo
test harnesses and doctests. See the [release runbook](scripts/release/README.md)
for individual suites and runner coverage. For scripts, install
`scripts/completion/requirements.txt` in a virtual environment, then run
`python3 scripts/ci/test_scripts.py`. Check skip counts and test filters.

Run `cargo run --locked -p zzclawterm-app --bin zzclawterm` for a graphical
smoke test. Install optional components through **Plugins**. The helper crates
and their lifecycle tests live in the separate
[plugins workspace](https://github.com/jackfahdinfork/zzclawterm-plugins/tree/zzclawterm/native);
the host workspace does not build or test those executables. See
[component verification](NATIVE_COMPONENTS.md) for host-side checks.

For the documentation site, use Node.js 22.13+ and the pnpm version specified
in [package.json](docs-site/package.json). Mirror changes to `docs-site/docs/`
under `docs-site/i18n/en/docusaurus-plugin-content-docs/current/` and add new
pages to [sidebars.ts](docs-site/sidebars.ts). From the repository root:

```bash
python3 scripts/ci/check_docs_translations.py
pnpm --dir docs-site install --frozen-lockfile
pnpm --dir docs-site typecheck
pnpm --dir docs-site build
```

### Ignored benchmarks and SFTP integration test

Ignored benchmarks are manual diagnostics, not CI gates. Run them by exact test
name in a release build on a recorded, otherwise idle machine; do not run a
blanket workspace `--ignored`, which would also select credentialed integration
tests and unrelated ignored fixtures:

```bash
cargo test -p zzclawterm-desktop --release --locked dense_action_link_selection_drag_benchmark -- --ignored --nocapture --test-threads=1
cargo test -p zzclawterm-desktop --release --locked overview_marker_fast_scroll_benchmark -- --ignored --nocapture --test-threads=1
cargo test -p zzclawterm-terminal-runtime --release --locked selected_occurrence_search_large_scrollback_benchmark -- --ignored --nocapture --test-threads=1
cargo test -p zzclawterm-desktop --release --locked root_render_hundred_sessions_eight_terminal_leaves_benchmark -- --ignored --nocapture --test-threads=1
cargo test -p zzclawterm-terminal-gpui --release --locked keyword_highlight_benchmark -- --ignored --nocapture --test-threads=1
cargo test -p zzclawterm-core --release --locked sustained_in_place_input_and_deletion -- --ignored --nocapture --test-threads=1
```

A benchmark exiting successfully means only that its assertions did not fail;
elapsed output is not a portable performance threshold. Record the commit,
OS/architecture, CPU/GPU, display scale, font, build profile, workload, sample
count, and raw output before comparing runs.

The ignored SFTP end-to-end test requires
`ZZCLAWTERM_TEST_SFTP_HOST`, `ZZCLAWTERM_TEST_SFTP_PORT`,
`ZZCLAWTERM_TEST_SFTP_USERNAME`, `ZZCLAWTERM_TEST_SFTP_PASSWORD`, and
`ZZCLAWTERM_TEST_SFTP_ROOT`. The root must already exist, be writable, and be safe
for the test to create and remove children. Use only an isolated test server and
disposable root, keep credentials out of command lines and logs, then run:

```bash
cargo test -p zzclawterm-files --test sftp_service_e2e --locked sftp_service_round_trips_file_manager_operations -- --ignored --nocapture --test-threads=1
```

### Release checks

The [packaging matrix](scripts/release/README.md#package-matrix) covers six
native targets and two Linux compatibility builds. Check the behavior on each
affected OS: automated archive, architecture and signature checks cannot
validate installation, restart, uninstallation, platform trust, PTYs, input
methods, rendering or real remote desktop interoperability.

Tests should live beside the behavior they cover. Storage, credentials,
encryption, backup, cloud-sync, known-host, and session changes must include
new-data round trips and representative legacy-data tests. Never log passwords,
private keys, OTP secrets, API keys, or unredacted terminal context.

## Pull requests

Use a Conventional Commit-style subject, for example
`fix(transport): handle closed SSH channels`. Describe behavior, architectural
ownership, commands and platforms tested, and any persistence, credential,
migration, or forked-dependency impact. Keep unrelated formatting or
generated metadata out of the change.

Keep pull requests focused and explain compatibility-sensitive decisions in the
description. Patched third-party dependencies are not vendored: each is a patch
series on a fork under <https://github.com/jackfahdinfork> on branch `zzclawterm`, pinned
by revision in the consuming workspace’s `Cargo.toml`. Change one by committing to its fork
branch and bumping that revision, and identify the upstream project/version or
commit, the reason for the modification, and the validation performed. `temp/vendor/`
holds untracked read-only copies for reading only; nothing there is compiled.

## Compatibility

Preserve existing table names, keys, serialized field names, document keys,
encryption prefixes, master-key wrapping, backup formats, and fallback
decryption behavior unless the change includes a tested migration path. Do not
overwrite user data until validation succeeds, and keep secret-bearing values
masked when returning settings to the UI.
