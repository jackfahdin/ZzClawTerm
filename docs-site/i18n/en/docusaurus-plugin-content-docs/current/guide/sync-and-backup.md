# Cloud sync and backups

Choose the task before transferring data to another computer.

| Goal | Where to start | Effect on existing data |
| --- | --- | --- |
| Keep selected settings in sync | Settings → Cloud Sync | Each device chooses which categories participate. |
| Save the full configuration | File → Export | Creates an encrypted `.zz` file including sensitive settings, independently of cloud categories. |
| Restore a complete configuration | File → Import → Restore ZzClawTerm backup | **Replaces this computer's configuration.** Back up first. |
| Add connections from another client | [Import wizard](./ssh-connection.md#import-sessions-from-other-clients) | Review records, credential associations and duplicates before saving. |
| Change the local data drive | Data directory in installed builds | Migrates the database, plugins and managed recordings. Takes effect after restart. |

## Set up cloud sync

1. On the computer with the data to keep, first export a `.zz` backup. Set a master password in **Settings → Security** and apply the change.
2. Open **Settings → Cloud Sync**. Choose storage, configure the account, location and remote namespace, and give this computer a recognizable name.
3. Review the sync categories, enable sync, save and test the connection. A successful test only verifies access to storage.
4. Choose **Push Now** for a new, empty remote space. If data is already present, review the differences first. If a preview appears, check additions, changes, deletions and deferred items before confirming, applying and publishing.
5. Check the result in the Cloud Sync panel before enabling startup checks, automatic pulls or automatic pushes.

### What gets synced

| Initial selection | Categories |
| --- | --- |
| Enabled (7) | Connections and groups, proxies and groups, tunnels and groups, commands and categories, notes and folders, custom themes, monitoring dashboards |
| Optional (6) | Saved accounts and connection passwords, managed SSH private keys, TOTP accounts (excluding HOTP), AI configuration, AI API keys and authentication headers, platform-specific shortcuts |

- Selecting connections does not select passwords or keys. AI configuration does not automatically include API keys. Another device may require credential associations or local file paths to be set again.
- Turning off a category takes effect after saving. **It does not erase existing local or cloud data.** Custom theme definitions can sync; the active theme, global window shortcut and host trust records remain device-specific.
- Anything you type in commands or notes is part of that category. Use the [security panel](./security.md) to manage credentials.

## Connect a second computer

Back up the second computer's existing configuration. Use the master password for the same cloud data. Specify the same storage location, directory or Gist ID and namespace, but a different device name. Review shared categories and save.

**Start with Pull Now and inspect the preview.** If storage appears empty, check the directory or Gist ID. Avoid overwriting existing data from a blank device. Once complete, check several connections, groups, commands, credentials and dashboards before enabling automatic sync.

## Resolve conflicts

Pause edits on other devices and keep a backup from each before resolving conflicts.

- **Local and cloud versions:** Compare device names, timestamps and change counts. Downloading the remote version replaces local changes within the sync scope. Uploading the local version supersedes the remote versions shown in the preview. If multiple branches exist, select a readable version to keep.
- **Category or field preview:** Check the origin of competing values and choose which to apply. Missing credentials or changed targets may defer some entries, leaving their local values intact. A successful publication does not guarantee every field was applied.
- **Stale preview or failed publication:** Preview again and check for other edits. If changes were applied locally but publication is pending, retry as instructed. Do not delete cloud objects by hand.

## Export and restore

1. Choose **File → Export**, set a **backup file password** and save the `.zz` file. The file password is separate from the master password used for cloud sync. Keep the password and file in separate safe places.
2. Back up the destination first. Finish transfers, disconnect active or starting connections in all windows, and apply or discard unsaved settings.
3. Choose **File → Import → Restore ZzClawTerm backup**. Review the replacement prompt, pick the file and enter its export password. Restart as prompted, then verify saved connections, accounts and notes.
4. The full backup contains application settings and sensitive configuration. Keep separate copies of external key files, recordings and other files. Install platform-specific components again if needed.

**Import individual records (in development):** Select connections, accounts and keys from a `.zz` file in the import wizard. Review duplicates and missing associations before saving. Avoid full restore if you only want to add a few records.

## Change the data directory

Installed builds default to `~/.zzclawterm/`. The Linux compatibility DEB uses `~/.zzclawterm-compat/`. Use the data directory setting to migrate or select an existing directory, then restart as prompted. Logs and bootstrap settings remain local to the original installation. Reconnect an offline disk and retry from recovery.

Portable builds use `data/` beside the program and do not offer directory switching. Quit before preserving the entire folder. See [Upgrade and recovery](../getting-started/upgrade.md).

## Provider configuration

### Common fields

No matter which provider you use, start by checking these fields:

- **Enable Cloud Sync**
- **Provider Configuration**
- **Device Name**
- **Remote Namespace**

These have specific meanings:

- **Device Name** is written into snapshot metadata so you can tell which device uploaded it
- **Remote Namespace** is the top-level path prefix ZzClawTerm uses for the cloud sync snapshot inside the selected provider

### WebDAV

When the provider is **WebDAV**, you will typically configure:

- **WebDAV Endpoint**
- **Provider Root** (optional)
- **Username**
- **Password**

WebDAV authentication supports both **Basic** and **Digest** auth. ZzClawTerm switches to Digest when the server requires it, improving compatibility with NAS / gateways that mandate Digest.

### S3-compatible storage

When the provider is **S3-compatible**, you will typically configure:

- **S3 Endpoint**
- **Bucket**
- **Region**
- **Provider Root** (optional)
- **Access Key ID**
- **Secret Access Key**
- **Session Token** (optional)
- **Virtual Host Style** (enable only if your provider requires it)

### Gitee Snippet

When the provider is **Gitee Snippet**, ZzClawTerm stores encrypted cloud sync objects in a Gitee code snippet.

Gitee's file-count limit includes snapshots, device commits, and pending markers. Many devices or unresolved branches may require a new snippet or another provider; synchronization never deletes unresolved branches to make room.

You will typically configure:

- **Gitee Personal Access Token**
- **Snippet ID**

### GitHub Gist

When the provider is **GitHub Gist**, ZzClawTerm authorizes GitHub with device flow and stores encrypted cloud sync objects in a private Gist.

You will typically:

- click **Connect GitHub**
- enter the device code on the GitHub authorization page
- grant the `gist` scope

During the GitHub device-flow authorization, ZzClawTerm creates and fills in a private Gist when no Gist ID is configured. When a Gist ID already exists, it validates and reuses that Gist.

### Google Drive / OneDrive / AliyunDrive

When the provider is **Google Drive**, **OneDrive**, or **AliyunDrive**, ZzClawTerm uses native desktop HTTP adapters to access the selected drive service.

The current implementation expects OAuth credentials to be entered manually:

- **Refresh Token**
- **Client ID**
- **Client Secret**
- **Access Token** (optional; refresh token is recommended for long-term sync)
- **Provider Root** (optional)

AliyunDrive also requires **Drive Type**, usually `resource`.

### Validation rules

The current implementation performs basic provider validation before actions are allowed:

- WebDAV requires an endpoint
- S3 requires both an endpoint and a bucket
- `Access Key ID` and `Secret Access Key` must be provided together
- GitHub Gist requires GitHub authorization; the Gist ID can be created and filled in during authorization or supplied for an existing Gist
- Google Drive / OneDrive / AliyunDrive require Refresh Token, Client ID, and Client Secret

A good habit is to run **Test Connection** before enabling any automatic strategy.

## Automatic sync strategy

### Check on startup

When enabled, ZzClawTerm checks the remote provider during startup to see whether a newer sync snapshot already exists.

Typical outcomes include:

- local and remote are already aligned
- the remote side has a newer snapshot available to pull
- local changes are pending upload
- both local and remote changed, so a conflict is detected

All providers, including GitHub Gist, also check every 15 minutes and when a window regains focus, with a 120-second focus throttle. Disabling startup checks skips only that trigger. Failures use backoff and valid server `Retry-After` hints; authentication failures pause until settings change.

### Auto-pull remote changes

When **Auto Pull Remote Changes** is enabled, if startup check or sync check finds that only the remote side changed, ZzClawTerm automatically pulls and applies the current remote snapshot.

This only handles cases with no unsynchronized local changes. Active sessions and unsaved settings drafts defer application until it is safe. If both local and remote changed, ZzClawTerm still enters conflict state instead of choosing one side automatically.

### Auto-push after local changes

When enabled, ZzClawTerm automatically pushes a snapshot after supported local configuration changes are saved, using a debounce window.

You can control:

- **Sync Debounce Seconds**

That makes the behavior closer to "push shortly after save" than to real-time bidirectional sync.

## Troubleshooting

- **Unavailable controls:** Check the master password, save any settings drafts, select at least one category and verify the endpoint and account authorization.
- **Connected but no data:** Compare the namespace, storage root and account. Check recent Cloud Sync activity. Testing access does not pull your data.
- **Changing the master password:** Save cloud account changes separately first. If the app creates and verifies a new sync space, check the new namespace and password on other devices. Existing offline backups still need their original file passwords.
- **Network usage:** Startup checks, periodic checks, upload verification, recovery and conflict handling all access storage. Unchanged data may be cached. Actual traffic depends on the provider and cache state.

### Older configurations and sync history

Earlier snapshot and field-merge configurations can present different previews. Snapshot sync keeps per-device commits, so simultaneous pushes may only show conflicts on a later check. Field merging keeps competing values for the same field. Initial migration may create and check an encrypted safety backup. Use compatible versions on all devices and retain your earlier backups and remote objects.
