# VNC Remote Desktop

A VNC session connects to virtual machine consoles, lab environments, or lightweight graphical desktops serving RFB. It shares the remote desktop pane with RDP, along with saved connections, recents, tabs, and split panes.

Install **VNC** in **Plugins**, or [import a signed component ZIP](../getting-started/installation.md#install-optional-components) offline.

## Connection configuration

### Basics

| Field | Description |
|-------|-------------|
| Host / Port | RFB service address; default port `5900` |
| VNC password | Password used by classic VNC Authentication |

### Security mode

| Mode | Behavior |
|------|----------|
| Auto | Negotiates from the security types the server advertises (default) |
| None | No authentication |
| VNC password | Classic VNC Authentication |

Classic VNC Authentication only uses the **first 8 bytes** of the password. ZzClawTerm rejects passwords longer than 8 bytes.

### Display

**Scale** is **Fit** (default), **Actual size**, or **Stretch**.

### Clipboard

**Clipboard** is on by default and syncs Latin-1 text. The limits come from the RFB protocol itself:

- Latin-1 text only; non-Latin-1 characters are rejected
- At most 1 MiB per transfer

This limit is deliberate — it keeps binary or oversized content out of the VNC protocol path.

### Session behavior

- **Shared session** — lets other viewers stay connected instead of disconnecting them
- **View only** — disables keyboard and pointer input

Both gates are enforced in the helper process, not merely hidden in the UI.

### Reconnect

**Reconnect** is on by default and retries a limited number of times on transient transport failures, defaulting to 5. The connect timeout is 15 seconds and the handshake timeout is 30 seconds.

## Connection path and display

For direct connections the VNC component speaks RFB over TCP. If a saved connection uses a proxy or SSH jump host, the app sets up a relay before handing the connection to VNC. A relay changes the network path, not the server’s authentication method. The VNC component itself does not provide TLS or VeNCrypt.

Display encodings include ZRLE, Tight (including JPEG) and Raw. Scaling only changes local display. A VNC tab does not provide command history, SFTP or SSH monitoring. Open a separate [SSH session](./ssh-connection.md) for these features.

## Error kinds

| Kind | Common cause |
|------|--------------|
| `Authentication` | Wrong password, or VNC password mode selected with no password set |
| `Protocol` | The server's RFB version or security type is unsupported |
| `Encoding` | An undecodable encoding arrived, such as an unnegotiated pseudo-encoding |
| `Transport` | Port unreachable, connection refused, or the link dropped |
| `Clipboard` | Clipboard content exceeded the Latin-1 or 1 MiB limit |
| `HelperMissing` | Install or repair VNC in Plugins and check the platform and architecture |
| `HelperCrashed` | The helper process exited during a live session |
