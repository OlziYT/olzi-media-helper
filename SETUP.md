# Desktop setup

[Download the package](https://github.com/OlziYT/olzi-media-helper/releases) for your computer. Use only media you have permission to download.

## Windows x64

Quit any running preview in the notification area before installing. Run the **win32-x64.exe** installer and choose whether to start at sign-in. Setup downloads yt-dlp, Deno, FFmpeg and FFprobe from their upstream releases and verifies the files against [runtime-lock.json](runtime-lock.json).

Open **olzi Media Helper** from Start. Right-click the tray icon for Settings or Quit. To remove it, use Windows Settings → Apps → Installed apps.

## Debian and Ubuntu x64

Install the .deb package with a graphical package manager or apt on a system with glibc 2.39 or newer. Open **olzi Media Helper** from the applications menu.

## macOS on Apple silicon

Open the .dmg and drag **olzi Media Helper** to Applications. This build is ad hoc signed, without Apple notarization. macOS may block it.

## First launch

Linux and macOS fetch and verify the pinned media tools on first launch. Open the toolbox after setup. Windows can install signed updates automatically. For Linux and macOS, download the new package to update.

## Portable archives

Extract the archive into a permanent folder. With Node.js 24 installed, run `node prepare-engines.mjs --desktop` there once. Open **Start.sh** on Linux or **Start.command** on macOS. Use the matching **Settings** launcher to change preferences.

## Development builds

Preview builds connect to the local toolbox at `http://127.0.0.1:3000` and use separate preferences. Install updates manually.

## Verification

Compare your download with its entry in **SHA256SUMS** using `Get-FileHash <file>` in PowerShell or `shasum -a 256 <file>` on macOS and Linux. To check build provenance with GitHub CLI, run

```sh
gh attestation verify <file> --repo OlziYT/olzi-media-helper --signer-workflow OlziYT/olzi-media-helper/.github/workflows/verify.yml --source-digest <commit>
```

[Report a problem](https://github.com/OlziYT/olzi-media-helper/issues/new/choose) · [Security](SECURITY.md) · [License](LICENSE)
