# Themes & Appearance

ZzClawTerm lets you tune the workspace appearance in fairly fine detail, including UI theme, terminal theme, fonts, and cursor behavior.

## UI theme and terminal theme

In **Settings → Appearance**, you can configure these separately:

- **UI Theme** — controls the app-wide color scheme
- **Terminal Theme** — controls terminal colors, or can follow the UI theme

If you just want a quick theme switch, you can also use **View → Theme** from the top menu.

### Follow system appearance

Choose **Follow system** under **Settings → Appearance → Theme mode**, then select the themes for **When the system is light** and **When the system is dark**. The default pair is GitHub Light / GitHub Dark. Appearance changes take effect immediately without restarting the app.

Terminals set to **Follow UI Theme** switch with the interface. An explicitly selected terminal theme keeps its colors. Switching to **Manual** restores your previous manual theme. Choosing a specific theme from **View → Theme** also switches to manual mode; choose **Follow system** to enable automatic switching again.

Appearance settings still use **Apply / Cancel** to save or discard edits. Existing configurations remain in manual mode, preserving their colors after an upgrade. Sync and backups store the mode and the two theme preferences; each device resolves them using its own system appearance. Automatic appearance changes do not write settings or trigger sync.

The built-in **WindTerm Dark** (`windterm-dark`) and **WindTerm Light** (`windterm-light`) themes are based on [WindTerm](https://github.com/kingToolbox/WindTerm)'s `dige-black` and `dige-white` palettes. They retain the 16 ANSI colors and adapt UI state colors for ZzClawTerm. Select either independently for the UI or terminal, or let the terminal follow the UI. To see the original terminal colors, turn off minimum contrast enhancement below; some ANSI colors in the light theme have low contrast on white.

The built-in **Dracula** (`dracula`) and **Dracula Light** (`dracula-light`) are based on the [official Dracula specification](https://draculatheme.com/spec): the dark theme uses Dracula Classic and the light theme uses Alucard Classic (cream background). The specification also defines Alucard's 16 ANSI colors, but its ANSI black (`#fffbeb`) is nearly invisible on a light terminal background. ZzClawTerm intentionally adapts ANSI black to `#1f1f1f` and ANSI white to `#6c664b` for readability; these two values therefore differ from the official ANSI mapping. The dark theme's bright black (`#6272a4`) is fairly dim; turn on minimum contrast if you need it more legible.

The theme list includes two high-contrast themes, suited for accessibility, bright environments, or screen sharing:

- **ZzClaw HC** — high contrast on a dark base
- **ZzClaw HC White** — high contrast on a light base

Select them like any other UI theme from **Settings → Appearance** or the **View → Theme** top menu.

## Custom themes

Open **Settings → Appearance → Manage themes** to browse built-in and custom themes. Selecting a theme changes only the local preview. Built-in themes are read-only; create a copy to edit them. Custom themes support editing, renaming, duplication, export, and deletion.

The editor separates UI and terminal colors, with visual pickers and color inputs. The preview includes UI controls, terminal examples, and the 16 ANSI colors. Invalid inputs keep the last valid preview; low contrast produces a warning.

**Save changes** persists the theme immediately. Saving an active theme refreshes every place using it. **Apply to UI / terminal** changes that scope only; **Apply to both** makes the terminal follow the UI. Unsaved edits can be saved and applied in one operation. Canceling settings does not undo confirmed manager operations. Appearance selectors and other settings still use the settings **Apply / Cancel** workflow.

Creation, duplication, and import produce drafts until saved. Leaving an edited draft offers Save, Discard, or Keep editing. Deletion requires confirmation: an affected manual UI theme falls back to GitHub Dark; automatic light and dark theme references fall back to GitHub Light and GitHub Dark, respectively. Terminals explicitly using the deleted theme follow the UI. Deletion cannot be undone.

JSON import and export remain compatible with Tauri single-theme files. Conflicting imported IDs receive a new ID. Exporting a valid draft does not save or apply it. Unknown fields and unsupported records are preserved. Concurrent edits produce a conflict while preserving the draft; export it, or discard and reload before retrying.

Syncing [custom themes](./sync-and-backup.md) shares their definitions. Each device keeps its own choice of active interface and terminal themes.

## Minimum contrast

**Settings → Appearance → Minimum contrast** automatically adjusts the terminal foreground color when it sits too close to the background, so a remote program's color choices stay readable under your current theme. Available steps:

| Step | Meaning |
|------|---------|
| Off | No adjustment; colors render exactly as the remote sends them |
| Slight boost | At least 3:1 contrast |
| Recommended: WCAG AA | At least 4.5:1 contrast |
| High contrast: WCAG AAA | At least 7:1 contrast |
| Maximum | At least 21:1 contrast, i.e. forced to pure black or white |

It only affects how terminal output is rendered; it does not change the theme's own color definitions.

## Background image

In **Settings → Appearance**, the main window can use a local wallpaper:

- **Background Image** — choose the local file rendered behind the main workspace
- **Image Sizing** — choose how the image is shown with `cover`, `contain`, `stretch`, or `tile`
- **Image Opacity** — control how strongly the wallpaper shows through the theme
- **Background Content Opacity** — control how translucent workspace panels and content surfaces become; lower values make the wallpaper more visible

This only affects the main window workspace. Settings and child windows stay solid so forms, dialogs, and secondary windows remain readable.

## Fonts and font size

In **Settings → Appearance**, adjust two font lists independently:

- **UI font family:** menus, panels and dialogs. The first choice is `Inter`. Increase UI font size to enlarge panel text.
- **Terminal font family:** terminal character cells. The first choice is `JetBrains Mono`. Pick a monospaced font for alignment and adjust the terminal size separately.

Missing characters use fallback fonts in order. Names are resolved against locally installed fonts, so the result can differ between systems. Check the effective list on the Appearance page. If only certain characters or symbols look wrong, check whether a fallback font contains those glyphs.

## Cursor

Appearance settings also expose terminal details such as:

- **Cursor style** — Block / Underline / Bar
- **Cursor blink**

If you switch between dark and light themes often, it is worth checking the terminal theme together with keyword highlighting and action links so the overall result stays readable.

## Language switching

Choose Simplified Chinese, Traditional Chinese, English, Japanese, Korean, French, Brazilian Portuguese or Russian in **Settings → General → Language**. The manual is available in Simplified Chinese and English. The interface language, [translation target](./translation.md) and language used by a terminal program can differ.

## Panels and workspace appearance

Besides colors and fonts, the workspace itself can be tuned to match your habits:

- Left and right panel widths are resizable
- Split ratios inside a tab are resizable
- Left and right activity bars can be shown or hidden quickly with shortcuts

These layout states are saved with app settings, which makes it practical to keep a preferred long-term workspace arrangement.

## Zoom and quick adjustments

ZzClawTerm provides these common shortcuts:

- **Zoom In** — `Ctrl / Cmd + =`
- **Zoom Out** — `Ctrl / Cmd + -`
- **Reset Zoom** — `Ctrl / Cmd + 0`

Use them to adjust readability during demos, screen sharing, or on high-DPI displays.
