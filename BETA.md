# Portable beta for testers

Use the Linux x64 or Apple silicon archive from the [official prereleases](https://github.com/OlziYT/olzi-media-helper/releases). These portable builds have no installer or automatic updates. The shared window and desktop launchers are available in builds containing the new settings code. Windows distribution is suspended while a detection is investigated. Keep system protections enabled. Stop if your system blocks a file.

## Verify the archive

Download the matching archive and SHA256SUMS. Compare the digest printed by `shasum -a 256 <archive>` with its exact entry. For a separate provenance check, use GitHub CLI with the downloaded archive path and the commit listed in the release notes.

```sh
gh attestation verify <archive> --repo OlziYT/olzi-media-helper --signer-workflow OlziYT/olzi-media-helper/.github/workflows/verify.yml --source-digest <commit>
```

## Run the offline test

Extract the archive into a new directory. From inside the extracted folder, use Node.js 24 to run `node smoke-test.mjs fixtures`. This starts the companion on the loopback interface, checks pairing, access controls and shutdown, and exits. Empty engine files stand in for external programs. No media or website is required.

## Desktop mode for development builds

Open **Settings.command** on macOS or **Settings.sh** on Linux, or run `./target/release/olzi-media-helper --settings-preview`. Settings work offline, even before engine setup. An OpenGL-capable desktop is required. Linux supports X11 and Wayland. The tray uses StatusNotifierItem over D-Bus. On desktops without a host, use the Settings launcher.

1. Keep the extracted folder in a stable location. Run `node prepare-engines.mjs --desktop` once from this folder. This downloads and verifies the four engines under `target/release/engines`.
2. With the local toolbox running at `http://127.0.0.1:3000`, use **Start.command** or **Start.sh**. The equivalent command is `./target/release/olzi-media-helper --desktop-preview`. The process stays available until you quit.
3. Choose your language and update channel (Stable or Beta). In the portable beta this changes the GitHub releases link only. Click Save to apply changes or Cancel to discard them. After engine setup, you can optionally enable startup at sign-in. This runs the current executable in the background without opening a browser. Disable the option before moving or deleting the folder.

Preferences for preview and stable builds are separate. The companion uses your Windows user registry, Linux user config directory and XDG autostart, or macOS user preferences directory and a per-user LaunchAgent. A desktop session or macOS policy can restrict login items. No system-wide service is installed.

## Try the development page

This step requires a local toolbox development server at `http://127.0.0.1:3000`. It is optional. Only use media you have permission to download.

1. Run `node prepare-engines.mjs` to fetch the external engines listed in runtime-lock.json. The script checks the download hashes and prints the engine directory.
2. Run `./target/release/olzi-media-helper "<engine directory>" "<existing output directory>"`, replacing both paths.
3. Open the temporary link printed in your terminal. Keep the link private. Stop the companion with Ctrl+C after testing.

See LICENSE for usage rights and THIRD-PARTY.md in the archive for dependency notices. Report security issues privately as described in SECURITY.md.
