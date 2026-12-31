# Keyboard shortcuts

These defaults apply to v0.3.3. Check **Settings → Shortcuts** for custom bindings. In a terminal, `Ctrl+C` usually interrupts a command. Use the Copy shortcut below instead. Your OS or desktop may intercept some combinations such as `Cmd+Tab` on macOS.

## Terminal

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Copy selection or visible terminal text | `Ctrl+Insert` or `Ctrl+Shift+C` | `Cmd+Shift+C` |
| Paste | `Ctrl+Shift+V` or `Shift+Insert` | `Cmd+Shift+V` or `Shift+Insert` |
| Paste Selected Text | `Ctrl+Shift+X` | `Cmd+Shift+X` |
| Find | `Ctrl+Shift+F` | `Cmd+Shift+F` |
| Clear all output and scrollback | `Ctrl+Alt+Shift+L` | `Cmd+Option+Shift+L` |
| Previous command | `Ctrl+Shift+←` | `Cmd+Shift+←` |
| Next command | `Ctrl+Shift+→` | `Cmd+Shift+→` |
| Select command block | `Ctrl+Shift+/` | `Cmd+Shift+/` |
| Clear Screen | `Ctrl+L` | `Cmd+L` |
| Select All | `Ctrl+Shift+A` | `Cmd+Shift+A` |
| Toggle local mode | `Ctrl+Enter` | `Cmd+Enter` |
| Sync Groups | `Ctrl+Shift+G` | `Cmd+Shift+G` |
| Show Command Suggestions | `Alt+R` | `Option+R` |
| Start or stop recording | `Ctrl+Alt+R` | `Cmd+Option+R` |

## Tabs and sessions

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Open saved connections | `Ctrl+Shift+T` | `Cmd+Shift+T` |
| Open New Session Menu | `Ctrl+Shift+O` | `Cmd+Shift+O` |
| Temporary Connection | `Ctrl+Alt+N` | `Cmd+Option+N` |
| Open Command Palette | `Ctrl+Shift+S` | `Cmd+Shift+S` |
| New Local Terminal | `Ctrl+Backtick` | `Cmd+Backtick` |
| Close Active Tab | `Ctrl+Shift+W` | `Cmd+W` or `Cmd+Shift+W` |
| Next Tab | `Ctrl+Tab` | `Cmd+Tab` |
| Previous Tab | `Ctrl+Shift+Tab` | `Cmd+Shift+Tab` |
| Next Terminal Group | Unassigned | Unassigned |
| Previous Terminal Group | Unassigned | Unassigned |
| Tabs 1–8; 9 selects the last tab | `Ctrl+1–9` | `Cmd+1–9` |
| Duplicate Session | `Ctrl+Shift+D` | `Cmd+Shift+D` |
| Reuse SSH Connection | `Ctrl+Shift+M` | `Cmd+Shift+M` |
| Duplicate Session and Run Command | `Ctrl+Alt+D` | `Cmd+Option+D` |
| Reuse SSH Connection and Run Command | `Ctrl+Alt+M` | `Cmd+Option+M` |

## View and layout

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Toggle Left Sidebar | `Ctrl+Shift+E` | `Cmd+Shift+E` |
| Right Sidebar | `Ctrl+Shift+B` | `Cmd+Shift+B` |
| Focus Pane | `Ctrl+Shift+Enter` | `Cmd+Shift+Enter` |
| Toggle workspace focus | `Alt+Enter` | `Option+Enter` |
| Use standard workspace layout | Unassigned | Unassigned |
| Use compact workspace layout | Unassigned | Unassigned |
| Open workspace layout menu | Unassigned | Unassigned |
| Fullscreen | `F11` | `Ctrl+Cmd+F` |
| RDP fullscreen | `Ctrl+Shift+Alt+F11` | `Ctrl+Shift+Option+F11` |
| Zoom In | `Ctrl+=` or `Ctrl+Shift+=` | `Cmd+=` or `Cmd+Shift+=` |
| Zoom Out | `Ctrl+-` | `Cmd+-` |
| Reset Zoom | `Ctrl+0` | `Cmd+0` |
| Open Settings | `Ctrl+,` | `Cmd+,` |
| Show/Hide AI Assistant | `Ctrl+Alt+I` | `Cmd+Option+I` |
| Show/Hide Quick Commands Panel | `Ctrl+Shift+P` | `Cmd+Shift+P` |
| Fill browser sign-in form | `Ctrl+Shift+U` | `Cmd+Shift+U` |

## Files, connections and security

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Rename File/Folder | `F2` | `F2` |
| Upload Files | `F3` | `F3` |
| Download | `F4` | `F4` |
| Duplicate Selected Saved Connections | `Ctrl+Alt+C` | `Cmd+Option+C` |
| Lock Screen | `Ctrl+Shift+L` | `Cmd+Shift+L` |

File actions require focus in the file browser. The command palette finds tabs, connecting sessions and saved connections. The Quick Commands panel finds and runs [quick commands](./quick-commands.md).

## Global window shortcut

Under **Settings → General**, record a combination to hide or restore workspace windows even while another app has focus. Sessions keep running. This shortcut stays on the current computer and is excluded from cloud sync. Linux requires an X11 desktop session. Choose a different combination if it is already registered.

## Customizing shortcuts

Use **Settings → Keybindings** to assign multiple key combinations to the same action or disable its shortcuts.

- Click **Add**, press the new combination, then press Enter or click **OK** to keep it alongside the existing bindings. On Windows, for example, you can add `Ctrl+V` to terminal paste and keep `Ctrl+Shift+V` and `Shift+Insert`
- Click **Edit** and record one combination to replace the entire list. Press Enter or click **OK** to confirm. Recording one of the defaults keeps only that combination.
- To free a key combination, click **Edit**, leave it blank, and click **OK**. The shortcut will show **Disabled**
- If the combination is already taken, the conflicting entry is named and nothing is overwritten
- **Reset** restores all defaults for one action. If another action uses one of those combinations, free it first. **Reset All** restores every action at once.
- The search box filters by name

**Switch to tab 1-9** is a template shortcut: record it by pressing your modifiers plus the digit `1`, and it expands to `1` through `9` at runtime.

Click **Apply** at the bottom of Settings to save changes. Full `.zz` backups preserve custom combinations and disabled shortcuts. Enable **Keybindings (separate for each platform)** to sync these settings between devices on the same platform.

## Command notes shortcuts (in development)

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Focus command notes | `Ctrl+Alt+Shift+N` | `Cmd+Option+Shift+N` |
| Open command notes panel | `Ctrl+Alt+Shift+M` | `Cmd+Option+Shift+M` |
