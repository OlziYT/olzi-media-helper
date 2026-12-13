# olzi Media Helper

[![Build and verify](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml/badge.svg)](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml)

olzi Media Helper is the desktop companion for **olzi Super Duper Tool Box**. It uses your internet connection to download public videos and processes them on your computer. You can save a video as MP4 or extract its audio as MP3. The development version also offers 24-bit WAV and FLAC, and a Matroska (MKV) option. Both MP4 and MKV copy the selected video and audio streams without re-encoding. MKV can also carry VP9, AV1 and Opus when available. This version does not fetch subtitles or alternate language tracks.

**Development version · 0.3.1-beta.3**

Windows, macOS and Linux share one Rust settings window. Open it from the notification area on Windows, the menu bar on macOS, or a supported StatusNotifier host on Linux. You can also run the companion with `--settings-preview` without any media engines. The settings process exits when the window closes. Its renderer uses OpenGL and follows the desktop theme and display scale where available.

The language defaults to the first supported system language. **Stable** selects stable releases only. **Beta** also includes newer prereleases. The GitHub link follows this choice. Changing channels does not downgrade an installed version.

A fresh interactive Windows installation selects Stable and preselects startup at sign-in and automatic updates. Clear either checkbox before installation or change it in Settings. The installer only offers automatic installation when the packaged binary can verify signed updates. Reinstalling keeps existing choices and silent updates leave preferences untouched. Portable builds do not enable startup by default. Scheduled checks and automatic installation are unavailable in these test builds. The signed updater targets Windows only.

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
| Windows integration | [windows.nsi](packaging/windows.nsi), [desktop.rs](src/desktop.rs), [settings.rs](src/settings.rs), [settings_ui.rs](src/settings_ui.rs), [DPI manifest](packaging/settings.manifest), [settings.rc](packaging/settings.rc) |
| Shared preferences and desktop integration | [Window](src/settings_ui.rs), [preferences](src/settings.rs), [Windows storage](src/settings_windows.rs), [Linux and macOS storage](src/settings_unix.rs), [Linux indicator](src/linux_tray.rs), [macOS menu](src/mac_tray.rs) |
| Update signatures and verification | [update.rs](src/update.rs), [windows-update.mjs](windows-update.mjs) |
| Media engine sources, versions and checksums | [runtime-lock.json](runtime-lock.json), [prepare-engines.mjs](prepare-engines.mjs) |
| Build and provenance checks | [verify.yml](.github/workflows/verify.yml) |

## What GitHub verifies

GitHub Actions runs tests and compiles the companion on Windows, macOS and Linux using the dependencies pinned in `Cargo.lock`. Headless UI tests render all seven languages in light and dark themes. Storage tests on macOS and Linux only write to temporary directories. Windows tests verify the menu and DPI awareness. These checks do not exercise a live graphical session. Offline checks exercise pairing, reopening, permissions and shutdown on all three platforms using empty media engine fixtures. The Linux and macOS jobs run these checks on the extracted portable archives. For each push to `main`, a separate job attests to the SHA-256 digests of the three standalone executables.

Maintainers can run **Build and verify** on `main` with the draft option selected. This attests the two portable archives and SHA256SUMS and creates a draft prerelease for review. Publishing requires a separate decision. We have yet to establish byte-for-byte reproducible builds.

Dependabot checks Cargo and GitHub Actions weekly. Security fixes are handled separately. All changes require review before merging. [Media engine checks](https://github.com/OlziYT/olzi-media-helper/actions/workflows/engines.yml) compare yt-dlp, Deno and FFmpeg versions daily. Review upstream advisories and verify new checksums before updating the engine lock file.

See the [security policy](SECURITY.md) for what these checks cover and how to report a concern.

## Rights

© 2026 OlziYT. All rights reserved. You may review the source and use the official software. Reusing the code requires prior written permission from OlziYT. See the [proprietary license](LICENSE) and [third-party notice](NOTICE.md).

## Distribution checks

| Native target | Automated coverage | Remaining manual checks |
| --- | --- | --- |
| Windows x64 | Rust and packaging tests, offline connection and shutdown | Clean install, update and removal, antivirus review |
| Linux x64 (amd64) | Offline connection from an extracted disposable Debian package with empty engine fixtures | Desktop integration on a clean system with glibc 2.39 or newer |
| macOS Apple silicon (arm64) | Portable archive, offline connection and visible settings window on a hosted Mac | Gatekeeper, menu bar and real installation on a clean Mac |

A manual **Build and verify** run on main also downloads the locked native Linux and macOS tools, verifies archive and executable hashes, and queries their versions. Leave **draft_beta** unchecked to test without creating a release. For a stable Cargo version the Linux job additionally builds a full Debian package and checks its contents and connection without uploading it. Only select **stage_deb** to keep a seven-day Actions artifact. An artifact in a public repository is downloadable. Review third-party redistribution rights, notices and corresponding source obligations before that run. No APT repository is configured.

After a maintainer publishes an immutable stable release with the official Windows installer, **Prepare WinGet manifests** generates review files from the exact release URL and SHA-256 digest. Validate the downloaded version folder with `winget validate --manifest <folder>`. Check the publisher, the proposed identifier `OlziYT.MediaHelper`, the installed files and silent install/uninstall on clean Windows before submitting the first [community manifest](https://learn.microsoft.com/windows/package-manager/package/repository). The workflow has no submission credentials and skips prereleases. After acceptance, [WinGetCreate](https://github.com/microsoft/winget-create/blob/main/doc/update.md) can prepare later updates.

Adding a CPU target requires a matching native runner, four verified engines, packaging and end-to-end testing. An architecture alias alone does not provide that coverage.
