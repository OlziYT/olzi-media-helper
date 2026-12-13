# Desktop setup

[Download the package](https://github.com/OlziYT/olzi-media-helper/releases) for your computer. Use only media you have permission to download.

## Windows x64

Quit the companion if it is running from the notification area. Run the **win32-x64.exe** installer and choose whether to start at sign-in. Setup downloads yt-dlp, Deno, FFmpeg and FFprobe from their upstream releases and verifies the files against [runtime-lock.json](runtime-lock.json).

Open **olzi Media Helper** from Start. Right-click the tray icon for Settings or Quit. To remove it, use Windows Settings → Apps → Installed apps.

## Linux x64 and macOS on Apple silicon

Extract the archive into a permanent folder. With Node.js 24 installed, run `node prepare-engines.mjs --desktop` there once. Open **Start.sh** on Linux or **Start.command** on macOS. Use the matching **Settings** launcher to change preferences.

## Development builds

Preview builds connect to the local toolbox at `http://127.0.0.1:3000` and use separate preferences. Install updates manually.

## Verification

Compare your download with its entry in **SHA256SUMS** using `Get-FileHash <file>` in PowerShell or `shasum -a 256 <file>` on macOS and Linux. To check build provenance with GitHub CLI, run

```sh
gh attestation verify <file> --repo OlziYT/olzi-media-helper --signer-workflow OlziYT/olzi-media-helper/.github/workflows/verify.yml --source-digest <commit>
```

[Report a problem](https://github.com/OlziYT/olzi-media-helper/issues/new/choose) · [Security](SECURITY.md) · [License](LICENSE)
