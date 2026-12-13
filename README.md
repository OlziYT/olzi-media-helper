# olzi Media Helper

[![Build and verify](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml/badge.svg)](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml)

olzi Media Helper is the desktop companion for **olzi Super Duper Tool Box**. It uses your internet connection to download public videos and processes them on your computer. You can save a video as MP4 or extract its audio as MP3. The development version also offers 24-bit WAV and FLAC, and a Matroska (MKV) option. Both MP4 and MKV copy the selected video and audio streams without re-encoding. MKV can also carry VP9, AV1 and Opus when available. This version does not fetch subtitles or alternate language tracks.

**Development version · 0.3.1-beta.3**

The Windows source now includes a native settings dialog, a notification area menu and seven languages. The dialog opens on demand. It follows the Windows display language by default and supports per-monitor DPI scaling. Startup is optional. This prerelease disables automatic installation of updates. The Windows build is for verification only.

**First planned stable release · 1.0.0**

The [prereleases page](https://github.com/OlziYT/olzi-media-helper/releases) lists portable test builds for Linux x64 and Apple silicon when available. Follow the [verification and offline test guide](BETA.md). Installer builds, Windows downloads and automatic updates are disabled while we investigate a [Windows antivirus alert](SECURITY.md). Keep your antivirus protection enabled.

[Report a problem](https://github.com/OlziYT/olzi-media-helper/issues/new/choose) · [Report a security concern privately](https://github.com/OlziYT/olzi-media-helper/security/advisories/new) · [Reporting guidelines and examples](CONTRIBUTING.md)

## How it works

The toolbox page communicates with the companion over a local connection. The companion contacts the media platform directly and prepares the file on your computer. It can save the result to your Downloads folder or hand it to your browser through a short-lived, single-use link.

## Where to review the code

When the toolbox requests a preview, the companion retrieves the cover image from the media platform on your device. It sends a short title, creator, duration and a limited-size image to the connected page when available. Missing artwork does not prevent downloading. Older clients still receive the original list of formats.

| What to check | Files |
| --- | --- |
| Local connection, access checks and shutdown | [main.rs](src/main.rs) |
| Supported links and media processing | [source.rs](src/source.rs), [media.rs](src/media.rs) |
| Temporary files and browser downloads | [transfer.rs](src/transfer.rs) |
| Windows startup and preferences | [windows.nsi](packaging/windows.nsi), [desktop.rs](src/desktop.rs), [settings.rs](src/settings.rs), [settings_ui.rs](src/settings_ui.rs), [DPI manifest](packaging/settings.manifest), [settings.rc](packaging/settings.rc) |
| Update signatures and verification | [update.rs](src/update.rs), [windows-update.mjs](windows-update.mjs) |
| Media engine sources, versions and checksums | [runtime-lock.json](runtime-lock.json), [prepare-engines.mjs](prepare-engines.mjs) |
| Build and provenance checks | [verify.yml](.github/workflows/verify.yml) |

## What GitHub verifies

GitHub Actions runs tests and compiles the companion on Windows, macOS and Linux using the dependencies pinned in `Cargo.lock`. Windows tests create the native settings dialog and notification menu without saving preferences. Offline checks exercise pairing, reopening, permissions and shutdown on all three platforms using empty media engine fixtures. The Linux and macOS jobs run these checks on the extracted portable archives. For each push to `main`, a separate job attests to the SHA-256 digests of the three standalone executables.

Maintainers can run **Build and verify** on `main` with the draft option selected. This attests the two portable archives and SHA256SUMS and creates a draft prerelease for review. Publishing requires a separate decision. We have yet to establish byte-for-byte reproducible builds.

Dependabot checks Cargo and GitHub Actions weekly. Security fixes are handled separately. All changes require review before merging. [Media engine checks](https://github.com/OlziYT/olzi-media-helper/actions/workflows/engines.yml) compare yt-dlp, Deno and FFmpeg versions daily. Review upstream advisories and verify new checksums before updating the engine lock file.

See the [security policy](SECURITY.md) for what these checks cover and how to report a concern.

## Rights

© 2026 OlziYT. All rights reserved. You may review the source and use the official software. Reusing the code requires prior written permission from OlziYT. See the [proprietary license](LICENSE) and [third-party notice](NOTICE.md).
