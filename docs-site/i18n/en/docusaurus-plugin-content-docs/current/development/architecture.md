# Architecture

The Rust and GPUI application workspace owns interaction, terminals and data management. Optional native components are built and released separately. This overview groups responsibilities and omits some `zzclawterm-` prefixes. Each crate's `Cargo.toml` defines its exact dependencies.

## Layers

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

`zzclawterm-core` defines UI-independent models, formats and policies. `zzclawterm-desktop` composes features, validates sessions and coordinates jobs. `zzclawterm-ui` provides controls and typography. Presentation crates receive snapshots and emit typed interactions. See [runtime development](./backend.md) for files, transport and monitoring.

## Startup

`crates/zzclawterm-app/src/main.rs` is the application entry point:

1. Resolve runtime directories and initialize logging.
2. Register embedded assets and shared components with GPUI.
3. Create the native root window and an `AppShell` Entity.
4. Let `AppShell` start `StoreRuntime` and load the bootstrap snapshot asynchronously.
5. After validation succeeds, create `ZzClawTermApp`, then restore the window layout and sessions.

`AppShell` also owns application-level loading, recovery, and pre-exit flushing. A storage startup failure enters a recovery view instead of constructing the main application from unvalidated data.

## State ownership

`ZzClawTermApp` is the GPUI composition center, while focused feature-state structs own major UI domains such as connections, sessions, terminal presentation, transfers, settings, security, AI, sync, and remote operations.

Each value has one writable owner. The remaining independent Entity stores own only state that `ZzClawTermApp` does not own:

- `StartupRestoreStore` for the startup restore queue
- `OverlayStore` for the quick-switch overlay

Views read authoritative state directly when building GPUI elements. Do not introduce same-frame publish/read-back projections or keep independently mutable copies in both a feature state and an Entity.

## Terminal data flow

```text
PTY / SSH / Telnet / Serial
   → zzclawterm-transport (SessionEvent)
   → zzclawterm-terminal-runtime (ingress, frame worker)
   → zzclawterm-terminal (parser, grid, snapshot)
   → zzclawterm-desktop (session, viewport, window)
   → zzclawterm-terminal-gpui (layout, input, paint)
```

Bounded queues deliver output. The runtime owns frame work, chunked search and event coalescing. During window transfers, desktop pauses ingress, drains ordered work and transfers the opaque `TerminalFrameSession`. The terminal state machine handles control sequences, encoding, Kitty graphics and Sixel. The rendering layer does not reparse output.

## Persistence and compatibility

`zzclawterm-store` executes database work through a dedicated `StoreRuntime`; the desktop submits typed requests through its UI or blocking clients. GPUI views never access redb directly.

Schema-neutral contracts such as configuration models, backup formats, cloud-sync documents, and encryption policies live in `zzclawterm-core`. Database implementation and legacy-data readers live in `zzclawterm-store`. Existing table names, keys, field names, encryption prefixes, `.zz` backups, and legacy fallbacks are compatibility boundaries.

## Native components and process boundaries

- **RDP Builtin and VNC:** `zzclawterm-remote-desktop` owns sessions, framebuffers, input, certificate policy and clipboard state. Separate helpers decode server data. They report decoder panics over IPC. The VNC helper also enforces view-only, sharing and clipboard policy.
- **Windows Native RDP:** When explicitly selected, the application hosts the system ActiveX/ATL component in process. COM objects stay on their creating UI/STA thread.
- **Other helpers:** The [plugin repository](https://github.com/jackfahdinfork/zzclawterm-plugins/tree/zzclawterm/native) owns SPICE, Android, Android MTP, managed Windows x64 X11 and Browser for Windows and regular Linux builds. Embedded browsing on macOS uses WKWebView.
- **Protocol and distribution:** The host pins a Git revision of the native protocol. `zzclawterm-plugin-host` verifies and installs [separately released components](https://github.com/jackfahdin/ZzClawTerm/blob/master/NATIVE_COMPONENTS.md). For application updates, `zzclawterm-updater` checks, downloads, verifies and prepares packages. Desktop handles scheduling, exit guards and progress UI.

## Dependency rules

Presentation crates must not depend on desktop, store, transport or each other. Use `zzclawterm-ui` for ordinary controls. See the [repository guidelines](https://github.com/jackfahdin/ZzClawTerm/blob/master/AGENTS.md) for allowed dependencies, test features and exceptions, and [GPUI desktop development](./frontend.md) for window and input rules.

## Terminal command completion boundaries

`TerminalAssistState.commands` is the sole mutable completion owner.
`CommandSuggestionFeatureState` holds the popup, selection, scroll, mode,
suppression, pending history entry, path runtime, search generation and refresh
task. Input and echo remain in `TerminalEditingState`; history and the runtime
client remain in `CommandFeatureState`.

Desktop separates `input`, `search`, `interaction`, `fill`/`paste`, `view` and
`diagnostics`. Hide, dismiss and session-switch transitions retain distinct
cleanup semantics. Core's `completion::merge` owns candidate merging and path
quotas. Runtime's `progressive::publish_progressively` awaits caller-owned
futures, publishing ordinary results first and nonempty paths once afterward.
It starts no tasks. Desktop owns path caches and I/O, GPUI scheduling, stale
result checks, terminal write authorization and echo confirmation. Incremental
results preserve selection by command only when session, mode, input version and
draft match. Data formats and completion timing are unchanged.
