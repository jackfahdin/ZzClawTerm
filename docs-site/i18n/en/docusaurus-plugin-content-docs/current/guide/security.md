# Security and authentication

Use **Security** in the sidebar for identities and trusted hosts. Use **Settings → Security** for the master password, locking and host key policy.

## Choose the right identity

| Tab | Purpose |
| --- | --- |
| Keys | Manage SSH identities. Add a local key, paste one or generate a pair. For external files, check paths and permissions after moving to another machine. |
| Accounts | Share a username and password between connections. Updating an account affects all connections that reference it. |
| Credentials | Offer fill suggestions for matching terminal prompts. Verify the host, prompt and matching scope before choosing a suggestion. |
| OTP | Manage [TOTP and HOTP](./otp-and-auth.md) and bind entries to connections. |
| Known hosts | Inspect remembered SSH host identities. Verify the new fingerprint if the identity changes. |

See [SSH identities](./ssh-connection.md) to choose between asking at connection time, storing a password in one connection and referencing an account. Terminal fill suggestions are separate from SSH authentication. Use post-login interaction rules for program prompts after login.

## Master password, cloud sync and offline backups

- **Master password:** Set it in **Settings → Security** to require verification when unlocking. It is also required to enable cloud sync.
- **Cloud sync:** Data is encrypted before transfer. Passwords, managed private keys, TOTP and AI credentials are optional. Selecting them includes that sensitive data. Disabling a category does not remove previously synced data.
- **Backup file password:** Enter it separately under **File → Export**. To restore a `.zz` file, enter the password used when it was exported. Full backups can contain credentials, OTP and settings. See [Cloud sync and backups](./sync-and-backup.md).

## Screen lock and app lock

### Manual lock

You can trigger lock from the UI or by keyboard shortcut at any time.

### Auto lock

In **Settings → Security**, once screen lock is enabled, you can also configure the idle timeout:

- `0` means no idle auto-lock
- Values greater than `0` trigger automatic lock after that many idle minutes

### Unlock behavior

- **With a master password** — entering the correct master password is required
- **Without a master password** — unlocking can happen directly

The app lock state is shared across the main workspace, modal child windows, and idle detection. When locked, terminal content and sensitive panels are covered; the lock protects the local ZzClawTerm workspace and local sensitive-operation entry points.

If you plan to use ZzClawTerm on a shared machine or during demos, enabling **master password**, **screen lock**, and **idle auto-lock** together is the safer setup.

## SSH host key policies

When SSH first connects to an unknown host, ZzClawTerm supports three policies:

| Policy | Behavior |
|------|------|
| Prompt | Ask whether to trust the host key on first connect (default) |
| Accept | Automatically accept new host keys |
| Strict | Reject all unknown host keys |

On first connection, compare the fingerprint with a trusted record or ask the administrator. If a known key changes, check for a reinstall or rotation first. Update only the verified entry; there is no need to clear other hosts.

## Recordings and diagnostics

**Record user input** is off by default. Enabling it may capture passwords or one-time codes. Even output alone can contain sensitive information. Review [recordings](./terminal.md) and the logs and runtime summaries from **Export Diagnostics** before sharing. A diagnostics bundle cannot restore configuration.

## Practical security advice

- Prefer **private key + OTP** in production environments instead of relying on one password
- Enable both **master password** and **screen lock** on shared computers or demo machines
- Save **jump host** and **proxy** definitions explicitly for environments that depend on them
- Verify the source of a new host key before trusting it
