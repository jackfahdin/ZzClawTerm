# Your first connection

No server yet? Open a local terminal with `Ctrl` + `Backtick` (`Cmd` + `Backtick` on macOS). The backtick is usually to the left of 1. Run `pwd` in PowerShell, macOS or Linux, or `cd` in Windows Command Prompt. You should see your local working directory.

## Connect over SSH

1. Choose **New Connection → SSH**. Enter a name, host, port (usually `22`) and username.
2. Choose a password, saved account or private key. For a one-time session, use the temporary connection action on the start page.
3. Save and connect. On first use, compare the host key fingerprint with the one provided by your server administrator before accepting it.
4. When the remote prompt appears, run `pwd` to check the remote directory. If authentication fails, check the username, port and authentication method.

## Browse files and reconnect

Open the file panel and navigate to a readable remote directory. Preview a small file or download it to your computer. Check the transfer panel for upload and download progress. For files only, create a [standalone SFTP connection](../guide/file-transfer.md).

Close the session and open it again from saved connections. To compare output, right-click the tab and select **Split Right (Duplicate Session)** or **Split Below (Duplicate Session)**. Duplicating a session may open a new connection.

## Import an existing list

Choose an import source in connection management. Review connections, accounts, keys and duplicates before saving. See [supported formats](../guide/ssh-connection.md#import-sessions-from-other-clients). If your other computer already runs ZzClawTerm, see [Sync and backup](../guide/sync-and-backup.md).
