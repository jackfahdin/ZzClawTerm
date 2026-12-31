# Terminal Features

This page covers terminal basics, command history and suggestions, the optional enhancements, SSH-specific helpers, and session recording.

## Core operations

### Search, copy, and the context menu

Use **Ctrl/Cmd + right-click** to open the terminal menu even when right-click is set to paste or do nothing, or a remote program has captured the mouse. The menu includes these actions:

- Copy / Paste
- Paste selected text
- Find text
- Search selected text online
- Translate selected text with a provider
- Clear screen / Clear all
- Select all

In **Settings → Interaction**, you can also adjust:

- **Copy on select** copies selected text when you release the mouse. Enable **Copy success notification** separately to see feedback.
- **Terminal right-click** (menu, paste, or no action). With Paste selected, right-click pastes even when a terminal program tracks the mouse. Use **Alt + right-click** to send the click to that program. If mouse tracking is off, it still pastes.
- Word separators
- Default character encoding

### Scrollback, fonts, and zoom

- The default scrollback buffer keeps **5000 lines**, adjustable from **100 to 100000**
- You can customize font family, font size, normal font weight, bold font weight, cursor style, and cursor blink
- Use the menu or keyboard shortcuts to zoom in, zoom out, or reset zoom; the terminal root coordinates zoom handling so nested workspaces do not process it twice
- **Hardware acceleration** is enabled by default; turn it off in **Settings → Terminal** when diagnosing rendering or driver issues

### Paste and input compatibility

- **Multi-line paste prompt** is on by default. Pasting multi-line text first opens a review window where you can paste directly, send line by line, or cancel
- Terminal settings can control image path pasting, so you can pass screenshot or local image paths to command-line tools
- **Allow OSC 52 clipboard writes** controls whether remote applications can write to your local clipboard through terminal output. It lets remote tmux or vim copy straight to your machine, at the cost of giving remote processes the ability to write your local clipboard
- On macOS, enable the IME compatibility option in **Settings → Interaction** if composition text, candidate windows, or special key behavior feels wrong
- On macOS, enable **Treat Option as Meta/Alt** in **Settings → Interaction** if you want `Option+f` to send `ESC` plus the key instead of typing `ƒ`
- In interactive programs such as vim, less, or top, ZzClawTerm suppresses command suggestions so history completions do not interfere with the program's own input handling

## Command history and suggestions

### Command history and notes

Search **Command History** on the right to find a previous command. Preview a long command before clicking Copy. Copying does not run it. To mark the output of a particular run, add a note such as “Disk usage before deployment” from the command block summary. Choose note search in terminal find to return to that block.

### Terminal find

`Ctrl / Cmd + Shift + F` opens terminal find. The find UI supports:

- Previous / next result navigation
- Current-result and total-result feedback
- No-result, searching, and invalid-regex states
- Reusing recent queries without retyping the full keyword

### Input suggestions

As you type a command such as `git `, suggestions can come from history, built-in command and option descriptions, custom specs and path lookups. Built-in descriptions come from local data and may be in English. Showing them makes no AI request and uses no model quota. To explain specific output, use the [AI assistant](./ai-assistant.md).

- **Open manually:** Press `Alt+R` (`Option+R` on macOS). On an empty line, you can see recent commands and pinned quick commands.
- **Open automatically:** Adjust suggestions in **Settings → Interaction**. Manual access still works when automatic suggestions are off. History length limits filter suggestions without deleting records.
- **Inspect and dismiss:** The popup opens above or below the cursor according to space in the pane. Its width adapts to the font and content. Preview long commands or dismiss the popup by left-clicking outside it or moving focus away.

### Path completion

For input such as `cd /var/lo`, `~/`, or a relative path, directory results join the popup when ready. History, flags, and subcommands appear without waiting for directory I/O.

- Available for local POSIX shells with shell integration evidence and SSH sessions with SFTP enabled. Windows local paths, ADB, and shell-only file backends are currently unsupported.
- Submitting a command suspends path completion until a fresh prompt identifies the original shell instance, user, and HOME. This also covers `sudo -i`, `su -`, nested SSH, and aliases that enter another environment. Ordinary completion remains available when file context is unknown.
- Each query reads at most 20,000 directory entries and 4 MiB of filenames. Large directories may produce incomplete results. Completion does not resolve link targets or user/group names; directory-only suggestions omit symlinks whose target type is unknown.
- When a right prompt cannot be distinguished from leftover input, automatic filling waits for unambiguous input evidence.

### Custom completion specs

The built-in command, subcommand and flag completion can be extended or overridden with your own specs, for internal tools or personal scripts.

Put `*.json` files in the `completions/` folder inside the configuration directory (next to the settings files):

```json
{
  "version": 1,
  "roots": [
    {
      "token": "deploy",
      "description": "Ship a release",
      "children": [
        {
          "token": "staging",
          "description": "Deploy to staging",
          "flags": [
            { "long": "force", "short": "f", "description": "Skip checks" },
            { "long": "env", "takes_value": true, "values": ["blue", "green"] }
          ]
        }
      ]
    },
    {
      "token": "ls",
      "flags": [{ "long": "all", "short": "a", "description": "Show hidden entries" }]
    }
  ]
}
```

- Commands and subcommands with the same name are merged; a flag with the same name **overrides** the built-in one, and everything else built in stays.
- Files apply in file-name order, and later files win.
- Edits take effect within a few seconds without a restart; removing a file restores the built-in completion.
- Each file is limited to 1 MiB, at most 64 files and 8 MiB total are read, and only regular `.json` files are used (symlinks are not followed).
- An invalid file is skipped. The log records only the reason. Loading runs on a separate background thread without delaying ordinary completion queries.
- Command, flag and value names may only contain letters, digits and `- _ . : / + @ , % = \`. Control characters are removed from descriptions, which are cut to 256 characters.

The directory is read on a separate background worker. Scans above 4,096 entries or temporarily unreadable directories retain the last successful catalog.

## Invoking AI from the terminal

The terminal context menu offers these AI entry points, each carrying the current session context automatically:

- **Generate command** — describe the goal and let AI produce a command card
- **Explain recent output** — send the session's latest terminal output to AI without copying logs by hand
- **Explain selected text** — explain a highlighted log fragment, error, or snippet
- **Analyze error** — hand the error context to AI for a fix suggestion
- **Fix selected text** — derive the next command from a selected error

During Agent execution, an output summary appears inline near the terminal. The line count is controlled by `Terminal Output Lines` in **Settings → AI → Agent Settings**; set it to `0` to disable it.

Modes, command cards, risk control, and provider/model configuration are documented in [AI Assistant](./ai-assistant.md).

## Command risk assessment

Commands you type manually go through the same risk assessment. When a rule matches, a prompt shows the risk level, why it matched, and a safer alternative; you can proceed anyway or switch to the alternative.

This requires **Command risk checking** in **Settings → AI**. The four tiers and how they are decided are documented in [AI Assistant → How the risk level is decided](./ai-assistant.md#how-the-risk-level-is-decided).

## Optional terminal enhancements

All of the following are off by default; enable what you need.

### Line numbers and timestamp gutter

In **Settings → Terminal**, you can enable:

- **Show line numbers**
- **Show timestamps**

When enabled, a gutter appears on the left side of terminal output, which helps when reading long logs, command output, or a recorded session.

### Action links

Action links are off by default. When enabled, ZzClawTerm can detect and open patterns such as:

- IPv4 addresses like `192.168.1.10`
- `host:port` pairs like `db.internal:5432`
- Archive names like `backup.tar.gz`

Notes:

- First enable **Action Links** in **Settings → Terminal**
- Opening a link requires **Ctrl / Cmd + click** to avoid conflicts with normal text selection
- The three matcher groups can be enabled or disabled separately
- **Insert commands into terminal** is on by default. Ctrl/Cmd+click or choose a command from the Alt+click menu to fill an empty prompt in the current session. Press Enter to run it. The command never overwrites existing input or goes to other sessions in the sync group. Turn this option off to run commands immediately. Opening links, copying and pasting are unchanged.

### Terminal row zebra stripes

**Terminal row zebra stripes** is on by default. Enabling it highlights the shell input region and the row you click, which helps locate the current input position in dense output.

When enabled, the **Alternate by row** sub-switch (off by default) replaces shell input shading with alternating backgrounds across input and output display rows. Soft-wrapped rows alternate individually; with wrapping disabled, each complete line alternates. The clicked row still takes priority. Turning off the main switch preserves the sub-switch preference.

### Low latency mode

**Low latency mode** is off by default. Enabling it temporarily skips command suggestions, keyword highlighting, and action-link enrichment to keep terminal input and scrolling on the shortest path. Useful during high-throughput output or on high-latency links, at the cost of disabling the other enhancements on this page while it is on.

### Keyword highlighting

Keyword highlighting is also off by default. After enabling it, ZzClawTerm applies built-in rules and then overlays your custom rules.

The built-in rules cover more than error keywords. They also include:

- Common state words such as error / warn / success / info / debug
- Dates and times
- Numbers, sizes, and durations
- Structured text such as addresses, URLs, UUIDs, and versions

You can define your own rules with:

- A custom rule name
- Separate colors for dark and light themes
- One matching pattern per line
- An option to continue matching across wrapped lines

#### Supported regex syntax

Patterns in custom rules are regular expressions by default. The engine is picked **automatically**: the standard linear engine compiles first and the enhanced engine is only used as a fallback, so everything listed below works without a switch.

The standard engine covers the usual subset: character classes, quantifiers, anchors, groups, capture groups, named groups, Unicode properties (`\p{...}`), possessive quantifiers (`a*+`), and the line boundaries `\b{start}` / `\b{end}`.

The enhanced engine adds:

| Syntax | Example | Notes |
|---|---|---|
| Look-around | `(?<=ERROR )\w+` | Lookahead and lookbehind, including variable-length lookbehind |
| Backreferences | `\1`, `\k<name>`, `\k<-1>`, `(?P=name)` | The standard engine supports none of them |
| Atomic groups | `(?>...)` | Avoids backtracking |
| Conditionals and assertions | `(?(1)yes\|no)`, `\K`, `\G` | Match position control |
| Newlines and control | `\R`, `\N`, `(*FAIL)` | Line breaks and control verbs |
| Define blocks | `(?(DEFINE)...)` | Defines reusable subpatterns |

A few things to keep in mind:

- Look-around only affects the **start** of a match. `(?<=ERROR )\w+` colors the word after `ERROR ` and leaves `ERROR` itself uncolored — exactly what the standard engine cannot express.
- The enhanced engine is a backtracking engine and matches more slowly than the standard one. The rule editor marks patterns that only compile on the enhanced engine with an **Enhanced engine** badge.
- Backtracking is bounded: when a pattern exceeds the step limit, that line is treated as "no match" and the scan stops, so painting never stalls.
- The enhanced engine does **not** support branch reset `(?|...)`, quoting blocks `\Q...\E`, grapheme clusters `\X`, duplicate names `(?J)`, control verbs such as `(*SKIP)`, `(*PRUNE)`, `(*THEN)` and `(*COMMIT)`, callouts `(?C...)`, or positional recursion `(?1)` / `(?0)`. A pattern using them is rejected and the rule editor reports the diagnostic.

#### Regex engine setting

**Settings → Terminal → Custom Rules** has a **Regex engine** option:

- **Automatic (recommended)**: falls back as described above, and most rules never need to think about it.
- **Standard engine only**: disables the enhanced engine. Useful when tracking down a rule that works but feels slow. Look-around patterns then report an explicit error instead of silently doing nothing.

Terminal find (`Ctrl+Shift+F` or `Cmd+Shift+F` on macOS) still uses the standard engine and does **not** support look-around. The enhanced engine currently applies to keyword highlighting only.

#### Import custom highlight rules

In **Settings → Terminal → Custom Rules**, click **Import** to import custom highlight rules from a JSON file.

Imports merge into your existing rules and do not clear the list:

- Rules with the same `id` are updated
- Rules with new `id` values are appended
- Empty `id` values are generated automatically
- Rules with an empty `name` or no valid `patterns` are skipped
- Rules whose patterns do not compile under the current engine policy are skipped, and the import result names the rule and the reason; if every rule is rejected, the import fails with an explanation

The recommended JSON shape is below. A top-level rules array is also supported.

```json
{
  "keyword_highlights": [
    {
      "id": "deploy-errors",
      "name": "Deploy Errors",
      "patterns": ["deploy failed", "rollback required", "fatal"],
      "color_dark": "#ff7b72",
      "color_light": "#cf222e",
      "enabled": true
    }
  ]
}
```

### Large-output protection

When a session produces too much output too quickly, ZzClawTerm can enter a temporary protection mode so the terminal remains responsive.

During that period, the app temporarily suppresses some expensive decorations and reports how many queued characters were skipped. Once pressure drops, normal rendering resumes. This is mainly intended for log storms or constantly streaming output.

### Large-output handling

Terminal output is processed in batches before the screen is updated. This helps preserve input responsiveness, scrolling, and search during `tail -f`, build logs, and other high-throughput output; it is enabled by default and requires no setting.

## SSH-specific helpers

### Keep-Alive

For SSH sessions, you can configure a Keep-Alive interval in **Settings → Terminal**:

- Default is **30 seconds**, adjustable from **0 to 600 seconds**
- Set it to `0` to disable it
- Useful for reducing idle disconnects on long-lived sessions

The same group also has a **Keep-alive mode** with **Disabled**, **Compatible**, and **Strict**. The current SSH runtime gives **Strict** the same transport behavior as **Compatible**; the option only records configuration intent.

### Remote host monitoring

SSH sessions can open five monitoring panels on the right: Resource Monitor, NVIDIA GPU Monitor, Ascend NPU Monitor, Process Manager, and Docker Manager. Their toggles, defaults, poll intervals, and capabilities are documented in [Remote Host Monitoring](./remote-monitoring.md).

## Translation and online search

After selecting text in the terminal, you can use the context menu to:

- Send the selection to an online search engine
- Open a translation dialog with an enabled translation provider

### Search engines

In **Settings → Search**, you can maintain a custom search engine list, with per-engine:

- Name
- URL template (using `%s` as the placeholder)
- Icon
- Whether it appears in the search menu

### Translation providers

**Google** and **Microsoft** require network access but no API keys; **DeepL**, **Baidu**, **Alibaba**, and **Youdao** only appear in the menu after you enter credentials in **Settings → Translation**. See [Translation](./translation.md) for the full description.

## Session recording

Press `Ctrl + Alt + R` (`⌘ + ⌥ + R` on macOS) to start or stop recording the active terminal. To choose a format for this recording, hold `Ctrl` (`⌘` on macOS), right-click the terminal and open **Session Logs**.

- **Transcript** saves searchable text with optional timestamps. Visible AI commands are filtered for sensitive content and marked with `[AI]` or `[AI:SSH]`.
- **Raw** saves the bytes received from the terminal. When input recording is on, a separate `.input.bin` file holds the input.
- **Asciicast** records timed output and terminal size changes. Choose a plain `.cast` file or a zstd-compressed `.cast.zst` file. Open a recording from the recording panel to pause, resume, change speed or restart. Playback tabs are read-only and do not run the recorded commands.

Search **Settings** for **Session Recording** to set the default format, filename template, folder and automatic recording. Leave the folder empty to use Downloads. You can override the format and automatic recording for one connection or through batch editing.

**Record user input** is off by default. Changes apply to the next recording. When enabled, Asciicast includes input events in the same file. Input can contain passwords or one-time codes that cannot be filtered reliably.
