# Install StackDock on a Mac

[Back to README](../README_en.md) · [简体中文](MACOS.md) · [Security](../SECURITY.md)

## 1. Choose the right download

Open **Apple menu  → About This Mac**. StackDock needs macOS 11 or later. Download the `aarch64` image if **Chip** shows an Apple M-series chip, or the `x64` image if **Processor** shows Intel. On macOS, the new features in v0.7.0 have only been through automated tests and have not been checked by hand (v0.6.0 had a basic hands-on check). In-app updates have only been verified with a real upgrade on Windows.

| Download from [v0.7.0](https://github.com/Venustar-ZL/StackDock/releases/tag/v0.7.0) | Purpose |
| --- | --- |
| [StackDock_0.7.0_aarch64.dmg](https://github.com/Venustar-ZL/StackDock/releases/download/v0.7.0/StackDock_0.7.0_aarch64.dmg) | Apple Silicon disk image |
| [StackDock_0.7.0_x64.dmg](https://github.com/Venustar-ZL/StackDock/releases/download/v0.7.0/StackDock_0.7.0_x64.dmg) | Intel disk image |
| [SHA256SUMS.txt](https://github.com/Venustar-ZL/StackDock/releases/download/v0.7.0/SHA256SUMS.txt) | Checksums for this release |

## 2. Verify the download

Save the image and the checksum list in the same directory. If you used Downloads, run these commands in Terminal to check just the Mac image. On an Intel Mac, replace `aarch64` with `x64` in the filename.

```bash
cd ~/Downloads
grep -F '  StackDock_0.7.0_aarch64.dmg' SHA256SUMS.txt | shasum -a 256 -c -
```

Look for `StackDock_0.7.0_aarch64.dmg: OK`. If there is no output, a file is missing, or the check fails, stop and check the source, version and filenames. A matching checksum only confirms that the file matches the published list.

## 3. Install and open the app

The v0.7.0 app uses ad hoc signing and has no Apple notarization. macOS may say it cannot verify the developer or check for malware when you first launch it, so you may need to allow it once. The DMG itself is unsigned and should normally open directly. Verify the source and checksum first. Follow [Apple’s instructions](https://support.apple.com/en-us/102445) only if you trust this build and accept the risk.

1. Open the DMG. If macOS blocks it, close the message and go to **System Settings → Privacy & Security**. Find the DMG file name in the Security section, click **Open Anyway** and confirm.
2. In the opened image, drag **StackDock** into **Applications**. Wait for copying to finish, then eject the image.
3. Launch StackDock from Applications. If macOS blocks it again, allow it the same way. This time the name shown is StackDock. You do not need to repeat this for the same version.

On older systems, look under **System Preferences → Security & Privacy → General**. The DMG of v0.5.0 and earlier has an ad hoc signature, so you may need to allow both the image and the app.

**Stop if macOS reports damage, malware or that the app will harm your computer.** Keep Gatekeeper enabled. On a managed Mac, contact your administrator if necessary.

## 4. Start your first service

![StackDock’s first-run screen on macOS with a directory picker, JDK detection and manual project creation](assets/macos-first-run-en.jpg)

1. Press `⌘4` to open **Toolchains** and run auto-detection. You can add missing runtimes manually. StackDock itself does not need Rust installed. Your project may need a JDK, Node.js, Python or Go.
2. Press `⌘O` to scan a trusted project directory and import the services you need. Review the working directory, startup and pre-build commands, and port before starting a service.
3. Inspect the live logs. Use `⌘3` to check listeners in Port Radar, `⌘1` to return to the service dock and `⌘K` to search for services.
4. Closing the window keeps services running by default. Reopen it from the Dock or menu bar. Choose **Stop All** to stop services, or press `⌘Q` to quit StackDock and stop its managed services.

[Memory measurements](PERFORMANCE.md) · [Third-party notices](../THIRD_PARTY_NOTICES.md)
