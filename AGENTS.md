# Repository Guidelines

## Project Overview

ZzClawTerm is a native GPUI desktop application written in Rust. It provides SSH,
local shell, Telnet, Serial, RDP, VNC, SFTP, tunnels, OTP, AI assistance, and
encrypted sync and backup in one workspace.

This repository is a Rust 2024 Cargo workspace using resolver `3`. Preserve
compatibility with existing ZzClawTerm configuration, credentials, backups,
cloud-sync data, known hosts, and sessions. Any incompatible data-format change
must include explicit conversion logic and tests.

## Workspace Structure

* `crates/zzclawterm-app`: executable entry point, bundled assets, logging setup,
  and root-window creation.
* `crates/zzclawterm-core`: UI-independent domain models, parsing, policies, AI
  settings/risk/provider logic, schema-neutral serialization and encryption
  contracts, command-completion fill planning and candidate merging, quick-command
  variable parsing/substitution, time-injected capability idempotency,
  and shared pure logic. Do not add GPUI
  dependencies here. Desktop authorizes and executes completion plans.
* `crates/zzclawterm-desktop`: GPUI application composition, `AppShell`,
  `ZzClawTermApp`, feature state, views, platform adapters, background-job
  coordination, service adapters, and GPUI Entity stores.
* Presentation crates depend on core, ui and i18n, never desktop, store,
  transport, gpui-kit or another presentation crate, including tests:
  * `zzclawterm-remote-monitor-gpui`: Stats/GPU/NPU/Processes/Docker panel entities,
    immutable projections, chart geometry and polling clocks. May also depend
    on remote-ops. Desktop owns refresh jobs, caches, host-token validation
    against the current session and SSH lease, and deferred snapshot delivery.
  * `zzclawterm-file-browser-gpui`: file cells, path projections, transfer queue
    presentation, transfer-browser row/tree/queue components and typed interactions,
    and preview components. May also depend on files and preview.
    Desktop owns panes, navigation, frozen operation targets and transfer jobs.
  * `zzclawterm-ai-gpui`: AI presentation contracts, layout, message/tool components,
    approval cards, and immutable transcript indexing/grouping/diff plans. May also
    depend on mcp-protocol for tool names. Desktop
    owns execution, approval validation, transcript scheduling and input entities.
  * `zzclawterm-notes-gpui`: note tree rows, visible-tree projection and editor
    presentation/formatting.
    Desktop owns document/input entities, 800ms autosave, conflicts and closing.
  * `zzclawterm-connections-gpui`: connection list panel, immutable snapshots,
    typed interactions, menus, drag presentation, connection details, secret-free editor
    option projections, batch field/layout metadata, and shared
    connection/batch editor presentation. Desktop owns catalogs, drafts, input
    entities, credentials, discovery, target validation, deferred snapshot delivery
    and saving. Its default-off `test-support` exposes controlled drag observations
    and render counters for desktop integration tests. Core's `connection_list`
    owns pure list projections, sorting, cache-key contracts and import summaries.
  The default-off remote-monitor `test-support` feature exposes only fixtures
  and observations needed by desktop integration tests.
* `crates/zzclawterm-executor`: UI-independent bounded blocking executor, cancellation,
  task results, metrics and worker shutdown. No workspace or GPUI dependencies,
  including tests. Desktop owns executor instances, scheduling and shutdown coordination.
* `crates/zzclawterm-host-tools-gpui`: Ports/Services panel entities, presentation,
  filtering, refresh clocks and task application. May depend on core, executor,
  i18n, remote-ops and ui; never desktop, store or gpui-kit directly, including tests.
  Desktop resolves hosts and SSH leases, pushes appearance and visibility, and
  presents confirmation requests. Its default-off `test-support` exposes only
  controlled fixtures and observations for integration tests.
* `crates/zzclawterm-i18n`: shared translation catalogs, locale normalization and
  one-time preload. No workspace dependencies, including tests. Desktop retains
  language settings and component-label updates, using the public rust-i18n
  backend bridge rather than compiling another catalog.
* `crates/zzclawterm-completion-runtime`: UI-independent completion worker, bounded
  queue, history caches, user-spec loader and progressive result publication. Only core is allowed as a workspace
  dependency, including tests. Desktop injects the blocking history repository
  and event sink and owns persistence, approvals, settings and UI lifecycle.
* `crates/zzclawterm-automation-runtime`: UI-independent ZzClawScript parser, bounded
  interpreter, structured tasks and streaming output matching. Only core is
  allowed as a workspace dependency, including tests. Desktop injects connection,
  credential and terminal capabilities and owns input authorization and UI.
  Script source uses version 2 of the existing terminal-macro document envelope;
  version 1 macro behavior and opaque future-document preservation remain stable.
* `crates/zzclawterm-mcp-host`: UI-independent loopback MCP service, authentication,
  client identities, cancellation routing, and atomic discovery-file I/O. It may
  depend on core and mcp-protocol only among workspace crates. Desktop injects
  discovery permissions and owns approval, capability execution, configuration
  paths, generation registration, and ephemeral credential lifetime.
* `crates/zzclawterm-agent-client`: UI-independent ACP clients for Codex, Claude Code,
  Gemini CLI, Antigravity CLI, OpenCode and custom agents, executable discovery,
  account/version/authentication probes, and owned child
  process trees and pipe readers. Only core is allowed as a workspace dependency,
  including tests. Desktop injects MCP helper paths/environment and callbacks,
  retaining task scheduling, UI state, persistence, credential guards and single-use
  ACP approval state. Generic ACP agents retain their own local tools; Codex and
  Claude retain their strict execution policies. The default-off `test-support`
  feature exposes only a deterministic test peer and controlled approval fixtures.
* `crates/zzclawterm-ai-client`: UI-independent native AI provider HTTP clients,
  request and streaming-response adapters, model discovery, and proxy handling.
  Runtime/task ownership and AI feature orchestration remain in desktop.
* `crates/zzclawterm-preview`: UI-independent image/PDF decoding, text preview
  parsing, delimited table ordering, pixel transformations and decoded-content contracts. Desktop owns
  fetching, job lifecycle, GPUI image conversion and preview caches. Its `icons`,
  `wallpaper` and `qr` modules own decoding; OTP URI interpretation stays in desktop.
* `crates/zzclawterm-translation-client`: UI-independent native translation HTTP
  clients and provider request/response adapters. Desktop owns translation
  tasks, settings persistence, credential state and presentation.
* `crates/zzclawterm-cloud-storage`: UI-independent native and OpenDAL cloud-storage
  adapters, OAuth device authorization, token-refresh sinks, and HTTP I/O counters.
  Sync orchestration, caches, and credential persistence remain in desktop/store.
  Its default-off `test-support` feature exposes local fixtures only for tests.
* `crates/zzclawterm-updater`: UI-independent native update HTTP checks, signed
  downloads, typed download/package errors, installation preparation, helper execution, and portable recovery.
  Desktop owns update state, scheduling, close guards, and native progress UI;
  cancellation and helper progress execution are injected through callbacks.
  These adapter crates may depend on `zzclawterm-core`, but not GPUI, desktop,
  store, other business crates, or each other, including in development dependencies.
* `crates/zzclawterm-browser`: UI-independent asynchronous helper supervision,
  bounded IPC queues, process-wide admission, watchdogs and ephemeral profile
  leases. It may depend on the pinned native protocol, never GPUI or desktop.
  Desktop owns tabs, credential resolution, component installation and presentation.
  WebView2 lives in the independent Browser helper in `zzclawterm-plugins`.
* `crates/zzclawterm-terminal`: terminal state machine, snapshots,
  control-sequence handling, encoding, and graphics protocols. It must remain
  independent of UI frameworks.
* `crates/zzclawterm-terminal-runtime`: UI-independent frame commands, parsing worker,
  coalesced events, chunked search and transport session event bridge. Only core,
  terminal, transport and recording are allowed as workspace dependencies,
  including tests. Desktop owns visibility, event application, session/window
  ownership and shutdown scheduling. Transferred frame sessions are opaque;
  its default-off `test-support` feature exposes only integration fixtures.
* `crates/zzclawterm-terminal-gpui`: GPUI-specific terminal layout, input,
  highlighting (including request keys and viewport range planning), images, and
  painting. Its `scrollbar`, `decorations`, `gutter` and `ime`
  modules own reusable presentation; desktop retains drag/session routing,
  action-link cache selection and composition editing state.
* `crates/zzclawterm-et`: UI-independent Eternal Terminal protocol, authenticated
  recovery, bounded replay and byte-stream client. It has no workspace dependencies.
  Transport owns dialing, SSH bootstrap and worker lifetimes; desktop owns auxiliary
  SSH recovery and notices. Session credentials are memory-only.
* `crates/zzclawterm-mosh`: UI-independent authenticated Mosh UDP protocol, state synchronization, framebuffer and prediction engine, adapted from NyaMosh. It has no workspace dependencies. Transport owns SSH bootstrap and worker lifetimes; desktop owns auxiliary SSH recovery.
* `crates/zzclawterm-transport`: local PTY, SSH authentication and channels, Mosh, ET, Telnet,
  Serial, tunnels, session lifecycle, tmux, and transfer-protocol runtime. It
  exposes file-session probe injection and must not depend on the file,
  recording, or remote-operations crates.
* `crates/zzclawterm-files`: local and remote file services, SFTP and shell file
  backends, file revisions, path safety, listing/sort and navigation policies, and
  file-transfer policies, transfer path helpers and time-injected progress gating. Desktop owns listing caches and navigation state. Its
  `external_edit` module owns private workspaces and blocking file watching;
  desktop injects platform permissions and owns editor/upload orchestration.
* `crates/zzclawterm-remote-ops`: system metrics, process management, Docker, and
  GPU/NPU operations over transport execution APIs. Docker state is shared by
  the desktop SSH connection lease, not owned by transport. Its `query` module
  owns process/Docker/accelerator matching and ordering; desktop owns query caches.
* `crates/zzclawterm-recording`: recording, transcripts, rotation, and terminal
  history search over the core and terminal contracts. Its `pipeline` module
  owns the recording writer, bounded queues, and coalesced events; desktop owns
  lifecycle coordination. Its default-off `test-support` feature exposes only
  cross-crate test helpers.
* These four crates remain independent of GPUI and desktop presentation types;
  the three business crates must not depend on each other.
* `crates/zzclawterm-ui`: shared GPUI theme tokens, the `gpui-kit`
  integration boundary, static icon catalogs/resolvers/rendering, and reusable
  ZzClawTerm presentation and interaction widgets. `ZzClawMarkdown` owns shared Markdown
  presentation; desktop owns persistent preview text states. Notes and file previews
  use its HTTPS-only image-source policy; other callers retain their existing policy.
  `presentation` owns stateless menu rows and panel
  headers. `child_window::shell` and `window_chrome` own reusable child-window
  presentation and placement; desktop injects application and platform policies.
* `crates/zzclawterm-sync`: UI-independent sync protocol and policies, including typed
  fixed/legacy publication decryption, parsing and identity validation. Its
  `auto_sync` schedule receives time from callers; desktop owns operations,
  task cancellation, safe-window checks, result mapping and history persistence.
* `crates/zzclawterm-store`: persistence implementation, transactions, redb
  schema, encryption adapters, and database compatibility readers. Keep pure
  data models and serialization policies in `zzclawterm-core`. The blocking store
  client exports and verifies migration safety backups off the UI thread.
* `crates/zzclawterm-remote-desktop`: UI-independent RDP/VNC session management,
  framebuffer and input models, certificate policy, clipboard state, and the
  RDP/VNC helper IPC contracts. It owns no protocol decoder; both live in the
  helper crates below.
* `crates/zzclawterm-android`: UI-independent ADB server client, shared device
  tracker, native Shell v2 and Sync channels, bounded Android helper IPC and
  screen process supervision. It may depend on core, but not GPUI, desktop,
  store, transport, files, or decoder libraries.
* Android, RDP, VNC and SPICE helpers live in the independent
  `jackfahdinfork/zzclawterm-plugins` repository under `native/crates/`. The application
  consumes `zzclawterm-native-protocol` at an exact Git revision. Decoder dependencies,
  scrcpy resources, helper versions and native component releases belong there.
  The VNC helper must continue enforcing view-only/shared/clipboard policy.
* `crates/zzclawterm-windows-rdp`: explicitly selected Windows Native RDP system
  component exception. Thread-bound ActiveX/ATL host and staged controller;
  COM runs on the creating UI/STA thread outside all GPUI borrows. No GPUI
  production dependency, no protocol decoder or exposed COM interfaces.
* `crates/zzclawterm-x11`: UI-independent X11 service discovery, authentication
  probes and native-helper process supervision. Only core and the pinned native
  protocol are allowed as workspace dependencies. Desktop owns preparation,
  prompts and settings; transport owns SSH forwarding and holds opaque runtime
  leases. Windows managed instances are application-wide, start manually or on authenticated
  X11 use, and stay running until explicitly stopped or the application exits; system/external servers
  are never stopped by the application.
* `crates/zzclawterm-otp`: bundled HOTP/TOTP implementation.
* `crates/zzclawterm-app/assets`: bundled icons and images. Assets under
  `icons/**` are normally tintable and rendered through `svg()` or
  `mono_icon()`; full-color assets use `img()` or `color_icon()`. Preserve the
  rendering distinction when adding assets.
* Third-party dependencies that ZzClawTerm patches are not vendored. Each is a
  patch series on a fork under <https://github.com/jackfahdinfork> on branch
  `zzclawterm`. Pin exact revisions in the consuming workspace. The host pins
  `alacritty`, `gpui`, `gpui-kit`, `portable-pty`, `russh`, `russh-sftp`,
  `SSH` (ssh-key), `suppaftp`, `zmodem2`, and `zzclawterm-plugins`. GPUI pins
  `xim-rs`. The native workspace pins `IronRDP`, `picky-rs`, `sspi-rs` and
  `vnc-rs`. Each branch carries
  a `ZZCLAWTERM.md` recording its base revision, its patches, and how they were
  validated.
* `temp/vendor/`: untracked, read-only copies of those sources, kept only so
  they can be read locally. Reference copies under `temp/vendor/` are not compiled.
  Build native helpers in the separate `../zzclawterm-plugins/native` checkout.
  The host consumes only the pinned Git revision of the protocol.

## Application Architecture

Native windows use the standalone GPUI fork's explicit `App::open_window_sync`
entry point. Workspace/session routing depends on registering a window before
returning its workspace ID. Preserve that ordering; upstream `open_window`
returns a cancellable task and is not a drop-in replacement for these calls.

`ZzClawTermApp` is the central GPUI composition owner. Feature-specific state
lives in focused structs for connections, commands, remote operations, remote
desktop, security, settings, AI, terminal presentation, sessions, transfers,
sync, translation, updates, tunnels, recording, and shell behavior.

Command completion state belongs to `TerminalAssistState.commands`, whose
`CommandSuggestionFeatureState` owns the popup, selection, suppression, pending
history entry, path runtime, search generation and refresh task. Input/echo stays
in `TerminalEditingState`; history and the runtime client stay in `CommandFeatureState`.
The completion feature separates input, search, interaction, fill, view and diagnostics;
core owns candidate merging, and completion-runtime publishes caller-owned futures.
Desktop retains path I/O, scheduling, stale-result checks and terminal fill authorization.

Settings transaction baselines and dirty domains belong to
`SettingsFeatureState.draft`; shell owns settings navigation only. Retained terminal
snapshots, rows and window synthesis belong to the desktop surface's
`RetainedSnapshotCache`; the surface retains authoritative history, viewport state
and GPUI lifecycle.

Persisted collections and compatibility-sensitive catalogs belong to their
feature owners. Schema-neutral persistence formats and parsing contracts belong
in `zzclawterm-core`; database execution and compatibility readers belong in
`zzclawterm-store`.

The GPUI Entity stores each own state that `ZzClawTermApp` does not own:

* `StartupRestoreStore`: startup-restore queue.
* `OverlayStore`: authoritative quick-switch overlay state.

For new or substantially changed features:

* Prefer a focused feature-state struct or a deliberately authoritative GPUI
  Entity over new top-level `ZzClawTermApp` fields.
* Keep exactly one authoritative mutable owner for each piece of state. Do not
  mirror independently mutable state between `ZzClawTermApp`, feature state, and
  Entity stores.
* If a method only reads and writes one feature-state struct, place that logic
  on the state and keep the `ZzClawTermApp` method as a notifier or adapter when
  needed.
* Keep GPUI element construction in views. Pure state types should not render
  UI.
* Use typed events to communicate from background jobs to GPUI state.
* Never perform filesystem, database, network, SSH, SFTP, subprocess, image
  decoding, or other blocking work in a render path or a long-running GPUI
  update callback.
* Keep terminal parsing, snapshots, graphics protocols, and wire handling in
  `zzclawterm-terminal`.
* Keep terminal layout, GPUI input adapters, highlighting, image presentation,
  and painting in `zzclawterm-terminal-gpui`.
* Keep transport, files, remote operations, and recording code independent of
  GPUI and desktop presentation types.
* Keep remote-desktop protocol and session logic in
  `zzclawterm-remote-desktop`; keep GPUI presentation in `zzclawterm-desktop`.
* Keep protocol decoders that parse server-controlled bytes in the helper
  crates, never in a crate the application links. Both helpers must translate a
  decoder panic into a fatal IPC error rather than dying silently. Windows Native,
  selected explicitly by the user, hosts the installed Windows system component
  in process; the IronRDP/VNC decoder isolation requirement continues to apply.
* Keep persistence logic out of GPUI views.

Use normal Rust module trees with `mod.rs` files or sibling module
declarations. Do not add `#[path = "..."]` declarations or `use super::*`
imports. Name dependencies explicitly, including in tests.

Avoid broad exports from crate roots and shared feature preludes. Import
models, services, GPUI types, and helpers from their authoritative modules.

## UI and Input Rules

Ordinary forms, prompts, searches, menus, selects, switches, and dialogs should
use the wrappers exposed by `zzclawterm-ui`. That crate owns the
`gpui-kit` integration, theme mapping, and stable ZzClawTerm component API;
desktop feature modules must not depend directly on `gpui-kit`.

Ordinary text inputs should use `zzclawterm-ui::ZzClawInput` and `ZzClawInputState`,
either owned by a focused feature or through the id-keyed registry in
`features/text_inputs.rs`. Do not add hand-painted ordinary text inputs.

Terminal input, paste review, and `RemoteTextEditor` are full editing surfaces
with dedicated selection, undo, IME, and command handling. Do not replace them
with single-line registry fields.

Text-field wrappers must have a definite height and width. Parent click
handlers must not immediately steal focus from a field. Keep controls usable
with keyboard navigation and ensure overlays and child windows restore focus
predictably.

GPUI's `overflow_y_scroll()` enables scrolling but paints nothing, and `scrollbar_width` only reserves gutter space, so use `ZzClawScrollable` (the `ScrollableElement` trait re-exported by `zzclawterm-ui`):

* In-flow containers: use `overflow_*_scrollbar()` instead of
  `overflow_*_scroll()`, and do not also reserve a `scrollbar_width` gutter -
  the bar overlays the content.
* Virtualized lists (`uniform_list`) and any caller-owned scroll handle: keep
  `track_scroll` on the list and attach `.vertical_scrollbar(&handle)` to the
  non-scrolling parent. An absolutely positioned overlay inside a scrolling
  element is translated by the scroll offset and would scroll away.
* Absolutely positioned popups must not use `overflow_*_scrollbar()`. The
  wrapper inherits only size and flex styles, so `position`/`top`/`left` would
  move onto the inner content node and break the popup's placement. Give the
  popup a non-scrolling shell and scroll an in-flow child instead.
* A `Scrollbar` inside a caller-positioned overlay needs
  `viewport_from_layout()`; otherwise it paints at the scroll handle's own
  bounds and ignores the overlay.

Scrollbars auto-hide (`ScrollbarMode::Hover`), installed once in
`theme_bridge.rs`. A bar fades in while the pointer is anywhere over its scroll
viewport or that axis is scrolling, and out after idle, so a horizontal bar is
discoverable without pinning it open. Two further consequences:

* A hand-positioned `Scrollbar` overlay must span the whole scroll viewport,
  not just the strip the track occupies. Reveal-on-hover watches the bar's own
  hitbox, so a strip-sized overlay only reacts within a track width of the edge.
  `overflow_*_scrollbar()` and `vertical_scrollbar(&handle)` already do this.
* Where the two axes ride different scroll handles they are separate
  `Scrollbar` elements with separate reveal state, and the upstream
  component's corner-avoidance does not apply, so inset one overlay by a track
  width.

Anything that writes `Theme::scrollbar_mode` or the `scrollbar*` colors directly
must call `Theme::sync_base(cx)` afterwards. `Scrollbar` reads the
`gpui_base::Theme` projection, which those assignments do not touch.

The terminal scrollback scrollbar is hand-rolled as a reserved flex column with
its own drag and overview ruler, and is deliberately exempt from all of the
above.

## Persistence and Compatibility

Changes involving redb, credentials, known hosts, OTP, cloud sync, portable
snapshots, `.zz` backups, AI or translation secrets, and application settings
are compatibility-sensitive.

Before changing these areas:

* Preserve table names, keys, serialized field names, document keys,
  encryption prefixes, master-key wrapping, backup formats, and fallback
  decryption behavior unless the change explicitly updates the data contract.
* Treat the WIT package `zzclawterm:plugin`, Wasm section `zzclawterm:plugin-api`,
  raster magic `ZZCT`, eight-byte snapshot magic `ZZCTSNAP`, and sync prefixes
  `ZZCTSYNC4` and `ZZCTSYNC5` as explicit contracts.
* Test both new-data round trips and loading representative data written by
  supported ZzClawTerm versions.
* Do not silently discard unknown or unsupported fields.
* Validate fully before overwriting existing user data.
* Keep secret-bearing values masked when returning settings to the UI.

`zzclawterm-store/src/storage/mod.rs` owns the database implementation, with
domain-specific modules under `zzclawterm-store/src/storage/`. Treat existing
redb data, `.zz` backups, master-key wrapping, encrypted payload formats, and
text-document fallbacks as public compatibility contracts.

## Security Rules

Never log or commit:

* passwords or decrypted saved credentials;
* private-key contents or passphrases;
* OTP secrets or generated codes;
* AI, cloud-sync, OAuth, snippet, or translation API secrets;
* unredacted diagnostics containing terminal output, command context, or user
  data.

Use custom redacted `Debug` implementations for secret-bearing structs when
debug output is required. Prefer typed secret wrappers and zeroize sensitive
buffers where practical.

Patching a third-party dependency means committing to its fork branch, pushing,
and bumping the pinned revision in the root `Cargo.toml`. Do not edit `temp/`.
Record the reason for the change and the validation performed on the patch
commit and in that branch's `ZZCLAWTERM.md`, and keep the patch series split by
concern rather than squashed. Prefer rebasing the series onto a newer upstream
revision over accumulating snapshots.

## Build and Development Commands

Use package-specific checks while iterating:

* `cargo check -p zzclawterm-app`
* `cargo test -p <crate-name>`
* `cargo run -p zzclawterm-app --bin zzclawterm`

SPICE, Builtin/IronRDP, VNC, Android, Android MTP, Browser (Windows and regular
Linux builds) and X11 Server (Windows x64) run in independently released helpers
acquired through `zzclawterm-plugin-host`. Windows Native RDP remains the
explicit in-process MSVC/ATL system-component exception.

`cargo run -p zzclawterm-app --bin zzclawterm` and the workspace default build compile
only application-owned crates. Install native components from Plugins or build
in `../zzclawterm-plugins/native` and set the applicable executable override:
`ZZCLAWTERM_RDP_HELPER`, `ZZCLAWTERM_VNC_HELPER`, `ZZCLAWTERM_SPICE_HELPER`,
`ZZCLAWTERM_ANDROID_HELPER`, `ZZCLAWTERM_MTP_HELPER`, `ZZCLAWTERM_BROWSER_HELPER`
or `ZZCLAWTERM_X11_HELPER`.
Debug builds also look beside the application executable. Android requires its
ADB/FFmpeg resources; use the independent repository's packaging instructions.

`scripts/release/package_native.py` produces application packages with MCP only.
Component publication uses the independent repository's protected signing pipeline
and a signed `index.json` on each component's GitHub Release (`native-<id>`,
or `x11-ipc2` for X11 Server). Component updates are manual; compatible
installations survive app upgrades. See [NATIVE_COMPONENTS.md](NATIVE_COMPONENTS.md).

Before review, run the relevant broader checks:

* `cargo check --workspace`
* `cargo test --workspace`
* `cargo fmt --all -- --check`
* `cargo clippy --workspace --all-targets`

Use `cargo fmt --all` only when intentionally applying formatting changes.

Platform-specific GPUI, PTY, Serial, SSH, clipboard, window, path, RDP/VNC,
and icon-rendering behavior must be verified on the affected operating system.

## Coding Style

Use standard `rustfmt` formatting and Rust 2024 idioms.

* Use `snake_case` for modules, functions, fields, and variables.
* Use `PascalCase` for structs, enums, and traits.
* Use `SCREAMING_SNAKE_CASE` for constants.
* Prefer explicit imports and narrow public interfaces.
* Prefer typed models and errors over loosely structured strings.
* Use small adapters at crate boundaries instead of importing
  application-wide models into low-level crates.
* Comments should explain invariants, compatibility constraints, ownership, or
  non-obvious performance decisions rather than restating code.

When splitting a large file, preserve its public facade where practical so
structural changes do not cause unrelated call-site churn. Prefer domain cuts
that move constants, records, helpers, tests, and dependencies together over
type-only splits that leave coupling behind.

## Testing Guidelines

Add tests beside the behavior being changed.

* Blocking executor queue, cancellation, panic and shutdown tests belong in
  `zzclawterm-executor`; application shutdown integration remains in desktop.
* Ports/Services panel state, jobs and rendering tests belong in
  `zzclawterm-host-tools-gpui`; application navigation, host resolution and
  confirmation-dialog integration tests remain in desktop.

* Frame queue, search worker, ingress routing, recording order and shutdown tests
  belong in `zzclawterm-terminal-runtime`; GPUI event-application tests stay in desktop.
* Terminal parsing, snapshots, graphics, selection, input, and rendering tests
  belong in `zzclawterm-terminal` or `zzclawterm-terminal-gpui`.
* SSH, Telnet, Serial, tunnel, protocol transfer, and terminal-session lifecycle
  tests belong in `zzclawterm-transport`. File and SFTP tests belong in
  `zzclawterm-files`; operation and recording tests belong in their owning crates.
* RDP/VNC protocol, framebuffer, input mapping, IPC, certificate, clipboard,
  and reconnect tests belong in `zzclawterm-remote-desktop`, `zzclawterm-rdp-helper`,
  or `zzclawterm-vnc-helper`. Helper crates carry a `tests/lifecycle.rs` covering
  the handshake, an ordinary disconnect, and crash/hang reaping; keep both in
  step when the IPC contract changes.
* Storage changes require round-trip and supported-format compatibility tests.
* Update HTTP, signature, package validation, replacement, and recovery tests
  belong in `zzclawterm-updater`. GPUI update state and native progress presentation
  tests remain in desktop. Release jobs run `portable_release_archive_round_trip`
  from the updater crate against the actual packaged ZIP.
* Credential and encryption changes require success, invalid-password,
  corrupted-data, and compatibility-format tests.
* GPUI state changes should test state transitions separately from visual
  rendering where possible.

Use descriptive, behavior-oriented test names.

## Commits and Pull Requests

Use Conventional Commit-style subjects:

`type(scope): imperative summary`

Common scopes include `terminal`, `transport`, `desktop`, `storage`, `ui`,
`remote-desktop`, `ai`, and `sync`.

Pull requests should include:

* a concise description of behavior and architectural impact;
* linked issues where applicable;
* commands and platforms tested;
* explicit notes for persistence, credentials, data compatibility, or forked
  dependency changes, including the fork branch and revision a bump moves to.
