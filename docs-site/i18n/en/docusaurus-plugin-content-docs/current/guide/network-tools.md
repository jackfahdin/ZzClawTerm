# Network Tools and local services

Start a service in **Network Tools** to let other devices access files on this computer. To reach someone else's file server, [create an SFTP or FTP connection](./file-transfer.md). To forward an existing service over SSH, use a [tunnel](./tunnels-and-proxy.md).

## Share a file temporarily

1. Prepare a folder containing only the files you intend to share. Select it as the root under **Network Tools → HTTP Server**.
2. Start with the loopback address and a free port such as `8080`. Start the service and open `http://127.0.0.1:8080/example.txt` in a local browser, replacing the file name with yours.
3. To share on your LAN, select the appropriate interface address, save and restart the service. Other devices use the reachable IP address of that interface and the port. If local access works but LAN access fails, check the interface, network isolation and firewall.
4. Stop the service when finished. Disabling directory listing only hides the list; clients that know a file path can still read it.

## Choose a service

| Service | Use | Check |
| --- | --- | --- |
| HTTP | Read-only downloads | Root directory and directory listing |
| TFTP | Exchange files with devices that use TFTP | UDP port, uploads and overwrite permissions |
| FTP | Passive file transfers | Login method, upload and overwrite permissions, passive port range |
| SSH / SFTP | Local terminal sessions, file access or both | Authentication, interactive shell and SFTP switches, shared root |
| Telnet | Devices requiring a plain-text terminal | Use a trusted network. Anonymous access requires loopback. |
| NTP | Answer SNTP time requests | Use the local clock or validated upstream time. Neither option sets your system clock. |

**For files only**, enable just SFTP in the SSH / SFTP service and choose a shared root. An interactive shell runs with the local process's permissions and is outside the SFTP directory restriction. Finish remote sessions and file transfers before stopping the service or changing its address.

If startup fails, read the status message. Another service may own the port, the current user may lack permission to bind it, the interface address may have changed or the folder may be unreadable. If FTP login succeeds but listing files fails, also check the passive port range.
