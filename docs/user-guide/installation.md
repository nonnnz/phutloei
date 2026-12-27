# Installing Phutloei

You need no Python, Docker or developer tools. You need 500 MB of disk space plus the model you choose.

The quickest way is one command, which checks the download before it installs. Run it again to update.

```powershell
irm https://raw.githubusercontent.com/nonnnz/phutloei/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/nonnnz/phutloei/main/install.sh | bash
```

The first is for PowerShell on Windows, the second for Terminal on a Mac. The rest of this page is for installing
by hand.

Downloads are on the [releases page](https://github.com/nonnnz/phutloei/releases).

| Computer | File |
| --- | --- |
| Windows 10 or 11, 64-bit | `Phutloei-windows-x64-setup.exe` |
| Mac with Apple Silicon, macOS 14 or later | `Phutloei-macos-arm64.dmg` |
| Mac with Intel, macOS 14 or later | `Phutloei-macos-x64.dmg` |

To check a download, compare it with `SHA256SUMS.txt` from the same release:

```bash
shasum -a 256 Phutloei-macos-arm64.dmg
```

```powershell
Get-FileHash Phutloei-windows-x64-setup.exe
```

## Windows

1. Run the installer. It installs for your user only and does not need administrator rights.
2. The installer is not signed yet, so SmartScreen may warn about an unknown publisher. Check the hash
   first. Then choose **More info**, **Run anyway**.
3. Phutloei opens Settings the first time, then lives in the notification area.

Windows does not let a normal program type into one that runs as administrator. Phutloei tells you when
that happens and puts the text on the clipboard.

## macOS

1. Open the disk image and drag Phutloei to Applications.
2. The app is not notarized yet, so macOS blocks the first launch. Check the hash first. Then open
   **System Settings, Privacy & Security** and choose **Open Anyway**.
3. In the setup screen, allow **Accessibility**. Phutloei needs it to type into other apps.
4. macOS asks for the **Microphone** the first time you dictate.

Because the app is not signed with a developer identity, macOS may ask for Accessibility again after an
update. If typing stops working, remove Phutloei from the Accessibility list and add it again.

## Choose a model

The setup screen lists the models. Start with the default. Choose Paxa if the computer is older or short
of memory. An interrupted download continues where it stopped, and every file is checked before use.

For a computer without internet, copy an installed model folder from another machine and use
**Settings, Models, Import model folder**. Only models from the built-in list are accepted.

## Uninstall

Remove the app the usual way. Models, settings and history stay in this folder, which you can delete:

- Windows: `%LOCALAPPDATA%\app.phutloei.desktop`
- macOS: `~/Library/Application Support/app.phutloei.desktop`

An API key saved in Settings is in the system keychain. Remove it first with **Settings, Privacy, Delete
transcripts and API key**.
