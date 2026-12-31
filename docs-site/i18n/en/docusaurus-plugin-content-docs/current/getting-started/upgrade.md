# Upgrade and recovery

Save your edits and let transfers finish. Note the installed version, package type and data path shown in Settings. [Back up your configuration](../guide/sync-and-backup.md) and separately save recordings, plugins and any key files kept outside the app.

## Moving from 0.2.x

Back up your configuration and keys, close all windows and manually install a 0.3 release for your architecture from [GitHub Releases](https://github.com/jackfahdin/ZzClawTerm/releases). Do not rely on the old updater for this transition. Preserve the entire `data/` folder for portable installations as described below. See the [v0.3.0 release notes](https://github.com/jackfahdin/ZzClawTerm/releases/tag/v0.3.0).

## Updating a 0.3 installation

Open **Help → Check for updates** and review the release notes. If your installation supports in-app updates, follow the download and install prompts. Stable builds check GitHub Latest; preview builds look for versioned prereleases. Externally managed installations may hide the update action.

| Installation | How to update |
| --- | --- |
| Windows installer | Keep `Uninstall.exe` in the installation directory. When detected, the app can run the installer. |
| Windows portable | Keep the `zzclawterm-portable` marker. A complete portable installation can replace program files in the app. |
| Windows MSI | Use the original deployment channel or the new MSI for your architecture. |
| macOS | A standalone `.app` in Applications supports in-app updates. To replace it manually, quit first and copy the app from the matching DMG. |
| Linux AppImage | In-app replacement requires a detectable original AppImage. Restore executable permission after a manual replacement. |
| Official Linux DEB or RPM | For recognized installations, the app can start a system package upgrade. It requests system authorization first and may prompt for the local sudo password. Compatibility DEBs stay on `glibc231`. |
| Linux compatibility tar.gz | Download the matching `_glibc231.tar.gz` manually and keep `data/`. |
| Managed or unrecognized package | Use the original package manager or download the same package type from the [installation guide](./installation.md). |

## Replace a portable installation manually

1. Quit and back up the entire old directory, especially `data/`. Extract the new package to another writable directory.
2. Check for the full program files and portable marker. Copy your complete `data/` into the new directory before the first launch. Never overwrite your data with the empty folder from the archive.
3. Launch from the new location. Check connections, keys, settings and recordings. On Windows, keep the packaged `conpty/` and MCP helper. For Linux compatibility archives, run `./start-zzclawterm.sh`.

## Missing data or components after an upgrade

- Stable installations default to `~/.zzclawterm/`, the Linux compatibility DEB to `~/.zzclawterm-compat/` and portable builds to `data/` beside the program. Preview builds have separate directories. For a custom data directory, reconnect the original drive and check the location shown in Settings or recovery.
- An empty workspace can mean you started a different package type. Use backup and restore to move between types. Do not copy a live database or overwrite your old data with an empty directory.
- Native components have separate releases. Compatible installations carry over. Update them manually under Plugins when prompted. Check the platform, runtime and host version if installation fails.
- If a signature or file check fails, stop and download the complete package from the matching release. If replacement fails and the app reports a backup location, keep that directory and the original data until you have verified recovery.
