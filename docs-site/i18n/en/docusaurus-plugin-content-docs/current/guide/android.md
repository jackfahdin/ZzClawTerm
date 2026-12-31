# Android shell, screen and USB files

**Choose Android (ADB) for screen control or a shell. Choose Android MTP for USB files only.** Install the corresponding component in Plugins. Both use the Android connection editor.

## Connect an ADB device and open its screen

1. Install Android. Connect the device to the computer running ZzClawTerm with a data cable, enable USB debugging and approve the computer on the device.
2. Create an Android connection, refresh the device list and check the device ID before connecting. For network ADB, the device must already be reachable from this computer’s ADB service.
3. Once connected, right-click the Android session tab and choose **Android Screen**. The screen opens in its own tab. Repeating the action focuses the existing screen.
4. Use the file sidebar or dual-pane file manager for files. Reconnect manually after a disconnect. Previously entered commands are not replayed.

**Phone attached to a different computer:** For example, if you use SSH on Windows to reach Ubuntu and the phone is connected to Ubuntu, the SSH terminal does not add Ubuntu’s USB devices to the Windows ADB list. Run ZzClawTerm on Ubuntu, or first connect and authorize Windows ADB using the device’s supported wireless debugging method, then refresh the device list.

## Transfer files without USB debugging

Install **Android MTP**, create an Android connection and enable USB file transfer (MTP). Unlock the phone, choose File transfer in the USB notification, then refresh and select the device. From `/` open a storage volume before creating folders or uploading files.

MTP supports local-to-device and device-to-local copies, progress and cancellation. Resolve conflicts by skipping or choosing a new name. Overwrite, pause/resume, direct remote-to-phone copies, shell and screen are unavailable. Check for incomplete files on the phone after an interrupted upload.

## Device missing

Check which computer has the device, the cable and USB mode. Approve ADB on the device if it is unauthorized. Release any MTP mount held by another file manager. On Linux, check USB permissions and your distribution’s MTP device rules.
