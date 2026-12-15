# Desktop setup

[Download the package](https://github.com/OlziYT/olzi-media-helper/releases) for your computer. Use only media you have permission to download.

## Windows x64

Run the **win32-x64.exe** installer and choose whether to start at sign-in. Setup downloads yt-dlp, Deno, FFmpeg and FFprobe from their upstream releases and verifies the files against [runtime-lock.json](runtime-lock.json).

When reinstalling, click **Install** to close the idle companion and idle MCP servers automatically. If a download or MCP tool is running, wait for it to finish and click **Retry**. For browser downloads, save the file first and quit the companion from the notification area. Save any open settings before retrying.

An MCP server can run without a tray icon. Your AI app stays open during the update. If it does not reconnect automatically, reconnect the server in the app. Connections to early local previews can stay on the old version until they reconnect.

Open **olzi Media Helper** from Start. Right-click the tray icon for Settings or Quit. To remove it, use Windows Settings → Apps → Installed apps.

## Debian and Ubuntu x64

Install the .deb package with a graphical package manager or apt on a system with glibc 2.39 or newer. Open **olzi Media Helper** from the applications menu.

## macOS on Apple silicon

Open the .dmg and drag **olzi Media Helper** to Applications. This build is ad hoc signed, without Apple notarization. macOS may block it.

## First launch

Linux and macOS fetch and verify the pinned media tools on first launch. Open the toolbox after setup. Windows can install signed updates automatically. For Linux and macOS, download the new package to update.

## Updates

Open **Settings** to check for a new version on your selected channel, even if automatic installation is off. Choose **Check now** to check again. The helper contacts `tools.olzi.dev` on Windows and GitHub on Linux and macOS. It does not send media links or filenames.

When a newer version is available, choose **Update now**. On Windows, save your settings and let transfers and MCP tasks finish. The companion verifies the signed release and installer before restarting. Automatic installation waits while you are using the download page, running a tool or saving a file. On Linux and macOS the button opens the release page for your new package. Local previews without a test signing key require a manual update.

## Portable archives

Extract the archive into a permanent folder. With Node.js 24 installed, run `node prepare-engines.mjs --desktop` there once. Open **Start.sh** on Linux or **Start.command** on macOS. Use the matching **Settings** launcher to change preferences.

## Development builds

Preview builds connect to the local toolbox at `http://127.0.0.1:3000` and use separate preferences. Install updates manually.

## Download folder

Open **Settings → Download folder**. Click **Browse…** or enter the full path of an existing writable folder, then click **Save**. **Use default** restores the system downloads folder. On Linux the picker uses Zenity or KDialog when available. You can always type the path.

The next direct download, queue item or MCP download uses this folder. Changing it leaves existing files and transfers already in progress where they are. If the folder becomes unavailable, reconnect the drive or choose another folder. When **Save with browser** is selected, the browser controls the location.

## Local MCP server

MCP is off by default. On Windows, select it during installation and launch the helper on the last page to see the app chooser. On any desktop, enable **Local MCP server** in **Settings**. If it is already enabled, choose **MCP apps**.

1. Review the detected apps and the paths shown. Detection checks local profiles and command names. It can find an old profile or miss a custom installation.
2. Select only clients you trust. **Save and add** enables the helper and registers `olzi-media-helper` for all your projects in the selected user profiles. Saving without a selection only saves the helper settings.
3. Check each result. Restart the configured clients and review any trust requests. If you have the original `olzi` entry, select that client again to rename it in place. The helper checks the executable path and arguments before renaming. Conflicting entries stay unchanged. When switching between preview and stable builds, remove the old entry in the client before adding the new one.

| Client | Default user file | Format |
| --- | --- | --- |
| Codex | `~/.codex/config.toml` | TOML, `mcp_servers` |
| Claude Code | `~/.claude.json` | JSON, `mcpServers` |
| Cursor | `~/.cursor/mcp.json` | JSON, `mcpServers` |
| VS Code with Copilot Global | `~/.copilot/mcp-config.json` | JSON, `mcpServers`, also shared with Copilot CLI |
| VS Code Local (legacy) | `Code/User/mcp.json` under the system configuration directory | JSON, `servers`, offered automatically only for an existing file |

**Manual setup** works even when no app is detected. Choose the client or generic JSON, then **Copy MCP configuration**. The helper checks the clipboard and displays the text for manual selection if copying fails. Merge the entry into the correct client file, keeping other settings, and save the helper settings. Keep the executable path private. For a remote workspace, configure the client on the machine that runs the helper.

The client starts the helper with `--mcp` over standard input and output. Preview builds use `--mcp-preview`. This opens no network port. Disabling MCP and saving closes open MCP sessions and stops pending work. Files already saved remain in place. Remove the `olzi-media-helper` entry from the client if you also want to stop its launch attempts. Silent updates preserve your choice.

The client can request downloads without another prompt from the companion. Use the client's approval controls for each write. Only use media you have permission to download. The source platform sees requests from your computer. The AI client sees the link you provide, available formats and languages when you inspect, and the saved filename when you download. Its own privacy settings apply.

- `media_inspect` accepts a canonical public HTTPS video URL in `url`. Use the returned language codes for track selection.
- `media_download` takes the same URL and an optional `format` (MP4 by default). For video, omit `resolution` for the best available quality or specify the exact shorter edge in pixels. The helper chooses the filename and saves in your [download folder](#download-folder) without overwriting existing files.
- Use `"format": "mkv", "all": true` for all compatible languages, or provide arrays such as `"audio": ["en", "fr"], "subtitles": ["fr"]`. For MP3, WAV or FLAC, select at most one audio language. For TXT or SRT, select at most one subtitle language. Transcripts require published or automatically generated captions. There is no speech recognition service.

Example tool arguments for a French text transcript

```json
{
  "url": "https://www.youtube.com/watch?v=eRsGyueVLvQ",
  "format": "txt",
  "subtitles": ["fr"]
}
```

## Verification

Compare your download with its entry in **SHA256SUMS** using `Get-FileHash <file>` in PowerShell or `shasum -a 256 <file>` on macOS and Linux. To check build provenance with GitHub CLI, run

```sh
gh attestation verify <file> --repo OlziYT/olzi-media-helper --signer-workflow OlziYT/olzi-media-helper/.github/workflows/verify.yml --source-digest <commit>
```

[Report a problem](https://github.com/OlziYT/olzi-media-helper/issues/new/choose) · [Security](SECURITY.md) · [License](LICENSE)
