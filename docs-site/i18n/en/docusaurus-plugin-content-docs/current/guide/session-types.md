# Session types

Choose a connection for the task before installing any components. A workspace can mix different session tabs. The active connection determines which file, monitoring and management actions are available.

## Terminals and devices

| Connection | Use it for | Requirements |
| --- | --- | --- |
| [SSH](./ssh-connection.md) | Remote shell, files, tunnels and host monitoring | SSH service, user and authentication. Files and monitoring depend on server permissions. |
| Local terminal | Run a shell on this computer | A local shell. You can set a working directory and a post-login command. |
| Mosh | Interactive sessions across network changes | SSH starts `mosh-server` remotely. The resulting UDP port must be reachable. |
| Eternal Terminal (ET) | Resume a remote terminal after interruptions | SSH and a running ET service with a reachable TCP port. |
| Telnet | Older equipment with a Telnet service | Host and port. Use a trusted network because Telnet itself is unencrypted. |
| Serial | Debug a locally attached device | Access to the serial port and matching baud rate, data bits, stop bits and parity. |
| [Android](./android.md) | ADB shell, device files and screen mirroring | Install Android and authorize the device. For USB files only, use Android MTP instead. |

## File transfers

- **SFTP:** Browse local and remote files without starting an interactive shell. Useful for accounts restricted to the SFTP subsystem.
- **FTP:** Select FTP, explicit FTPS or implicit FTPS to match the server. FTPS adds TLS to FTP and is distinct from SSH-based SFTP.

Neither file session provides an interactive terminal. For commands alongside files, use the SSH file panel. See [File transfers](./file-transfer.md).

## Remote desktops and web pages

| Connection | Use it for | Component |
| --- | --- | --- |
| [RDP](./rdp.md) | Windows hosts and other RDP services | RDP Builtin, or Windows Native RDP on Windows |
| [VNC](./vnc.md) | Existing desktops or virtual machine consoles | VNC |
| [SPICE](./spice-and-browser.md) | A virtual machine console, including temporary `.vv` import | SPICE |
| [Browser](./spice-and-browser.md) | A website or management console in your workspace | Browser on Windows and Linux glibc 2.35 builds; WKWebView on macOS |

For a single Linux graphical application, try [X11 forwarding over SSH](./ssh-connection.md). See [Installation](../getting-started/installation.md) for optional components.
