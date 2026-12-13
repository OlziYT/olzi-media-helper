# Security policy

## Report a security concern

[Report a vulnerability privately](https://github.com/OlziYT/olzi-media-helper/security/advisories/new) if you find a vulnerability, an unexpected update, a checksum mismatch or an antivirus detection.

Include the affected version, operating system, impact and steps leading to the issue. For antivirus alerts, include the product and detection name. Keep your antivirus enabled and avoid repeating an installation that triggered an alert.

Remove personal information first. Do not attach executables, media files, private keys, tokens or raw logs.

## Current status

On December 12, 2026, Kaspersky reported `PDM:Trojan.Win32.Generic` during a test of the Windows 0.3.1 preview. The cause remains under investigation. This repository does not distribute Windows executables. Portable test packages are limited to Linux x64 and Apple silicon.

The review beta disables installer packaging and automatic updates. Version 1.0.0 is reserved for the first stable release.

## Build and update safeguards

The [dependency monitor](https://github.com/OlziYT/olzi-media-helper/actions/workflows/engines.yml) checks the full Cargo lockfile against RustSec and checks upstream engine versions daily and on changes to either lockfile. It verifies the audit tool's SHA-256 before use. Known vulnerabilities and yanked packages fail the Rust check. Maintenance warnings remain visible for review. These checks cover known issues and do not determine an antivirus verdict.

- **Build provenance.** Read-only jobs compile the companion and calculate its checksums. A separate job attests the checksums from the same run on the main branch. The manual draft job hashes and attests the two portable archives without executing their contents. Verify the commit, workflow and file digests before publishing. Keep the prerelease flag selected.
- **Update verification.** The Windows release verifier checks an Ed25519 signature against an embedded public key. It checks the channel, platform, version, expiry, official download URL, file size and SHA-256 digest. The private release key must stay outside the repository and GitHub Actions.
- **Release integrity.** Before signing an update manifest, the maintainer must verify the final installer’s attestation against the approved repository, workflow and commit. Immutable releases protect published files from replacement. A valid attestation establishes provenance but cannot guarantee that software is safe.
- **Recovery.** Distribution must stop if a key or release is suspected of compromise. Replacing an embedded trust key requires a separate recovery procedure. Automatic key rotation and threshold signatures are not implemented.
