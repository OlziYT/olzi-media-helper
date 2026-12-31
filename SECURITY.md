# Security

[Report a vulnerability privately](https://github.com/OlziYT/olzi-media-helper/security/advisories/new). Include the version, operating system and steps to reproduce. For a detection, include the product, detection name and file hash. Keep protection enabled. Omit private paths, media links, credentials, raw logs and executables.

## Verification

- [Builds](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml) use the locked Rust dependencies. Release packages include SHA-256 checksums and GitHub attestations for the downloadable files. See [verification instructions](SETUP.md#verification).
- The installer checks both archives and extracted media engines against the SHA-256 values pinned in the source.
- The [dependency monitor](https://github.com/OlziYT/olzi-media-helper/actions/workflows/engines.yml) checks RustSec advisories, yanked crates and upstream media engine versions daily.
- Dependabot handles GitHub security alerts separately from monthly maintenance. RustSec may publish an advisory before GitHub has a matching alert.
- On `main`, the monitor tries a targeted Cargo update for blocking RustSec findings. It keeps only patch increases and checksums for existing crates.io packages, validates the locked graph and runs the audit again. Incompatible changes and unresolved findings require manual intervention.
- The monitor opens a pull request for `Cargo.lock` only. It can start the verification run for its own patch and squash-merge the exact commit after successful Windows, Linux and macOS audits. A changed base, modified patch, failed test or closed pull request stops the merge. Branch protection remains in force.
- Build provenance identifies the source and workflow. It cannot certify software safety.

## Detection history

Kaspersky reported `PDM:Trojan.Win32.Generic` on a local Windows preview on December 12, 2026. No vendor verdict is recorded here.
