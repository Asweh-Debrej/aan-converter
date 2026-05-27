# Installation

## Windows

1. Download the latest `.msi` or `.exe` installer from your distribution channel.
2. Run the installer. Administrator rights are required for the per-machine option.
3. WebView2 ships with Windows 11 and recent Windows 10 updates. If the app shows a blank window, install the [Evergreen WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## macOS

1. Download the `.dmg`.
2. Drag **Aan Converter** into **Applications**.
3. The first launch may prompt about an unidentified developer if the build is unsigned. Right-click the app and choose **Open** to bypass once.

## Linux

1. Download the `.AppImage`, `.deb`, or `.rpm`.
2. AppImage: `chmod +x Aan-Converter*.AppImage && ./Aan-Converter*.AppImage`.
3. Debian / Ubuntu: `sudo apt install ./aan-converter_*.deb`.
4. Fedora: `sudo rpm -i aan-converter-*.rpm`.

## Uninstall

- Windows: Settings → Apps → Aan Converter → Uninstall.
- macOS: drag **Aan Converter** from Applications to the Trash.
- Linux: `sudo apt remove aan-converter` (or remove the AppImage file).

User data (history, presets, settings) is stored in your OS application data folder. Remove it manually if you want a fully clean uninstall:

- Windows: `%APPDATA%\id.aan.converter`
- macOS: `~/Library/Application Support/id.aan.converter`
- Linux: `~/.local/share/id.aan.converter`
