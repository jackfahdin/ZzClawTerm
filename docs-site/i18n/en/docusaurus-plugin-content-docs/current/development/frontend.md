# GPUI Desktop Development

ZzClawTerm's native interface lives in `crates/zzclawterm-desktop`, while shared controls live in `crates/zzclawterm-ui`. The desktop layer includes GPUI state, views, window interaction, platform adapters, and integration points for background-job results.

## Entry point and windows

`zzclawterm-app` creates the root window and `AppShell`. After storage bootstrap completes, `AppShell` creates the `ZzClawTermApp` Entity and starts workspace restoration.

Use `App::open_window_sync` from the pinned GPUI fork for native workspaces and child windows. Register a window before returning its workspace ID so session routing can find it immediately. Upstream `open_window` returns a cancellable task and cannot replace this call directly. Windows communicate through Entities, typed state or callbacks.

## Module structure

```text
crates/zzclawterm-desktop/src/
├── app_shell/       # Root shell, startup/recovery/quit lifecycle, native menus
├── entities/        # Authoritative window runtime, startup restore, quick switch Entities
├── features/        # Focused feature state, runtime adapters, and views
├── i18n/            # Locale loading and translation
├── models/          # Desktop presentation models
├── http/            # Native HTTP adapters
└── terminal.rs      # Terminal presentation entry point
```

`features/` groups connections, sessions, terminal behavior, settings, security, transfers, tunnels, sync, AI, remote operations, layout, and panels by domain. Add behavior to the domain that owns it instead of creating a general migration bucket or shared prelude.

## State management

`ZzClawTermApp` composes focused feature-state structs. A method that only changes one domain should generally live on that state. Keep a thin `ZzClawTermApp` adapter when GPUI notification, window access, or cross-domain coordination is required.

Follow these ownership rules:

- Each mutable value has one authoritative owner.
- Do not keep writable mirrors in both `ZzClawTermApp`/feature state and an Entity store.
- Views read current state directly; they do not publish and read back snapshots during render.
- Cross-thread work returns through typed events or typed task results in a GPUI update.

## Views and controls

Helpers that build GPUI elements remain with views or desktop features. Do not move view construction onto pure state merely to reduce the number of `impl ZzClawTermApp` blocks.

Ordinary inputs, selects, menus, switches, and dialogs use the stable component API exposed by `zzclawterm-ui`. Desktop features do not depend directly on `gpui-kit`. Ordinary text fields use `ZzClawInput`/`ZzClawInputState` or the id registry in `features/text_inputs.rs`, with definite dimensions around the input.

Terminal input, paste review, and `RemoteTextEditor` are full editing surfaces and must not be replaced by ordinary single-line inputs.

## Input and native window interaction

Global shortcuts and pointer events route from the root view into the active feature. Event handlers should deliberately choose when to call `cx.stop_propagation()` and must avoid parent click handlers that steal focus from text fields.

Platform-specific window, clipboard, drag-and-drop, PTY, and IME behavior requires validation on the affected operating system. New child windows should reuse the established window lifecycle and modal coordination patterns.

## Terminal presentation and fonts

- `zzclawterm-terminal` owns the grid, scrollback, control sequences and graphics protocols. `zzclawterm-terminal-runtime` handles event bridging, search and frame work.
- `zzclawterm-terminal-gpui` handles pixel layout, key events, selection, highlights and painting. Use the UI font for menus and panels and the terminal font for the character grid. Check measurement against painting after changing fonts, fallback or zoom, especially near split-pane boundaries.
- `ZzClawMarkdown` in `zzclawterm-ui` provides shared Markdown presentation. Notes and file previews allow only HTTPS image sources. Desktop owns persistent preview text state.
- Use `ZzClawScrollable` for ordinary scrolling regions. For virtual lists and positioned popups, attach the scrollbar to a stationary shell so the bar stays in place as content moves.

## Internationalization

The application has eight JSON catalogs in `crates/zzclawterm-i18n/locales/`: `zh-CN`, `zh-TW`, `en`, `ja`, `ko`, `fr`, `pt-BR` and `ru`. Update all eight for new interface text. Keep keys and placeholders consistent. Desktop owns language switching and component labels without compiling a second catalog.

The documentation site separately maintains Simplified Chinese and English. See [documentation site setup](./setup.md#develop-the-documentation-site) for pages, navigation and component checks.

## Background work and tests

Render paths and long GPUI update callbacks must not perform database, filesystem, network, SSH, SFTP, subprocess, or image-decoding work. Use GPUI executors, dedicated runtimes, or an existing job coordinator, then update authoritative state when the result returns.

Test state transitions through pure methods where possible. GPUI interaction tests use adjacent `#[gpui::test]` modules or the existing test context. Window, clipboard, drag-and-drop, and IME changes also require a platform smoke test.
