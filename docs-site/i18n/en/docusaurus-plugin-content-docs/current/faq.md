# FAQ

## Installation and updates

### Which file should I download? What if there is no update action?

Choose the package matching your OS, architecture and installation type on [GitHub Releases](https://github.com/jackfahdin/ZzClawTerm/releases/latest). Use a `.dmg` for an initial macOS install. Older systems such as Ubuntu 20.04 need a Linux compatibility package. In-app updates depend on the package type; otherwise use the original channel. See [Installation](./getting-started/installation.md) and [Upgrade and recovery](./getting-started/upgrade.md).

### Why are my connections missing after an upgrade?

Check that you launched the original installed, compatibility or portable build. Regular installations default to `~/.zzclawterm/`, the Linux compatibility DEB uses `~/.zzclawterm-compat/` and portable packages use `data/` beside the program. Reconnect a custom data drive if offline. Avoid overwriting old data with an empty directory.

### Why did a component download fail or stay on the previous version?

Compatible components stay installed. Check for component updates separately in **Plugins**. Verify GitHub access, platform, architecture and runtime dependencies. You can also [import a matching signed ZIP](./getting-started/installation.md#install-optional-components). Get a fresh official package if verification fails.

## Connections and files

### How can I transfer files with SFTP access but no shell?

Create a standalone SFTP connection. If SSH login works but browsing fails, check the SFTP setting, server subsystem and directory permissions. FTP/FTPS uses a different connection type. See [File transfer](./guide/file-transfer.md).

### Why did editing a downloaded file leave the server unchanged?

Opening with the system application gives you a local copy. To send changes back, configure an editor and choose the external editor action. Save the original temporary file and check the upload prompt. If you saved a new copy, upload it manually. See [File transfer](./guide/file-transfer.md).

### Why does the file browser not follow `cd`?

The SSH terminal needs to report its directory, and automatic following must be enabled in the file panel. Navigate manually when the path is unknown. Check transfer settings for the download destination.

### Can I mirror a phone attached to another computer over SSH?

SSH does not attach a remote USB device locally. The computer running ZzClawTerm needs ADB access to an authorized device. MTP supports USB file transfers only. See [Android](./guide/android.md).

### Where can I troubleshoot X11, remote desktops or serial ports?

- **X11:** Check forwarding in the SSH connection, the local server under **Settings → X11** and the [remote setup](./guide/ssh-connection.md#x11-forwarding).
- **Desktop:** See [RDP](./guide/rdp.md), [VNC](./guide/vnc.md) or [SPICE](./guide/spice-and-browser.md). Windows Native RDP and RDP Builtin have different requirements.
- **No serial ports:** Check OS detection, permissions and exclusive access, then reopen the port list.

## Workspace and security

### How do I keep sessions running? Why can I unlock without a password?

Minimize the window or use the [global window shortcut](./guide/keyboard-shortcuts.md#global-window-shortcut). Closing the last workspace exits the app. Hiding does not lock it. Enable a master password under [Security](./guide/security.md) to require authentication.

### Can I restore a backup if I forgot my master password?

There is no master password recovery feature. Preserve the original data. If you have a `.zz` backup and its file password, follow the [restore procedure](./guide/sync-and-backup.md). Check the backup date and contents first; restoring replaces the current configuration.

### Why is there no copy feedback? Why are links inactive?

Check both copy on selection and copy feedback under **Settings → Interaction**. Enable action links under **Settings → Terminal** and hold `Ctrl` (`Cmd` on macOS) while clicking. Keyword highlighting, line numbers and timestamps have separate switches. See [Terminal features](./guide/terminal.md).

### Why are host metrics missing or different from Task Manager?

Select a supported terminal and check panel visibility under **Settings → Terminal**. Host panels and the application performance monitor measure different things. See [Host monitoring and application FPS](./guide/remote-monitoring.md).

### Why does Ask have no models? Does translation require AI?

[Ask](./guide/ai-assistant.md) needs both an enabled provider and an enabled model. External agents do not add models to Ask. [Translation](./guide/translation.md) is separate. Google and Microsoft need network access but no API key.
