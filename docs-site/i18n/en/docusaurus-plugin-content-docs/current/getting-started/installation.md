# Download and install

Choose one file under **Assets** on the [latest stable release](https://github.com/jackfahdin/ZzClawTerm/releases/latest). Use `x64` for 64-bit Intel and AMD processors, or `arm64` for 64-bit ARM and Apple silicon. If you already have a setup, read [Upgrade and recovery](./upgrade.md) first.

## Windows

On Windows 10 or 11, choose one of these:

- **Installer:** Run `-setup.exe` and follow the wizard. This is the usual choice for a personal computer.
- **Portable:** Extract the entire `_portable.zip` into a writable folder and run `ZzClawTerm.exe`. Keep the `zzclawterm-portable` marker, `conpty/` and the helper beside it. The first launch creates or uses `data/`.
- **MSI:** For machine-wide or managed installation. Stable releases only.

## macOS

Check About This Mac. On macOS 12 or later, choose `_arm64.dmg` for Apple silicon or `_x64.dmg` for Intel. Open the image, drag ZzClawTerm to Applications, eject the image and launch the installed app.

The updater uses `.app.tar.gz`. If macOS refuses to open the app, check the source, architecture and file integrity. Run `shasum -a 256 filename.dmg` and compare the result with `SHA256SUMS` from the same release. Download the file again if the values differ.

## Linux

Use `ldd --version` to check glibc and `uname -m` to check the architecture. Choose `x64` for `x86_64` and `arm64` for `aarch64`.

| Environment | Installation |
| --- | --- |
| glibc 2.35 or later | Choose the standard `.deb` on Debian or Ubuntu, or `.rpm` on distributions such as Fedora. Alternatively, make the `.AppImage` executable and run it. |
| glibc 2.31 to 2.34, including Ubuntu 20.04 | Choose the `_glibc231.deb`, or extract `_glibc231.tar.gz` to a writable location and run `./start-zzclawterm.sh` inside it. |

The standard build needs a working graphics driver and an X11 or Wayland desktop. For graphics issues with the compatibility build, try `zzclawterm-compat --software` in an X11 session, or `./start-zzclawterm.sh --software` for the archive. See the [compatibility build notes](https://github.com/jackfahdin/ZzClawTerm/blob/master/scripts/compat/linux-focal/README.md).

## Install optional components

Local terminals, SSH, standalone SFTP and serial sessions work out of the box. Use **Plugins** to install RDP Builtin, VNC, SPICE, Android, Android MTP, Browser or X11 Server as needed.

Component availability can differ from the application. For example, the Linux ARM64 compatibility build needs a component matching both `aarch64` and `glibc-2.31`. A different architecture or runtime cannot substitute for a missing build.

For offline installation, get the signed ZIP matching your OS, architecture and runtime from [component releases](https://github.com/jackfahdinfork/zzclawterm-plugins/releases). Import it in Plugins **without extracting it**. Windows Native RDP, the system web view on macOS and external X servers on macOS or Linux do not need the corresponding managed component.

Continue to [Your first connection](./quick-start.md), [Session types](../guide/session-types.md) or [Development setup](../development/setup.md).
