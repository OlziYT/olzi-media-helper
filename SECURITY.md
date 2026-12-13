# Security

[Report a vulnerability privately](https://github.com/OlziYT/olzi-media-helper/security/advisories/new). Include the version, operating system and steps to reproduce. For a detection, include the product, detection name and file hash. Keep protection enabled. Omit private paths, media links, credentials, raw logs and executables.

## Verification

- [Builds](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml) use the locked Rust dependencies. Release packages include SHA-256 checksums and GitHub attestations for the downloadable files. See [verification instructions](SETUP.md#verification).
- The installer checks both archives and extracted media engines against the SHA-256 values pinned in the source.
- The [dependency monitor](https://github.com/OlziYT/olzi-media-helper/actions/workflows/engines.yml) checks RustSec advisories, yanked crates and upstream media engine versions daily.
- Build provenance identifies the source and workflow. It cannot certify software safety.

## Detection history

Kaspersky reported `PDM:Trojan.Win32.Generic` on a local Windows preview on December 12, 2026. No vendor verdict is recorded here.
