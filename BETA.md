# Portable beta for testers

Use the Linux x64 or Apple silicon archive from the [official prereleases](https://github.com/OlziYT/olzi-media-helper/releases). These command-line builds have no installer or automatic updates. Windows distribution is suspended while a detection is investigated. Keep system protections enabled. Stop if your system blocks a file.

## Verify the archive

Download the matching archive and SHA256SUMS. Compare the digest printed by `shasum -a 256 <archive>` with its exact entry. For a separate provenance check, use GitHub CLI with the downloaded archive path and the commit listed in the release notes.

```sh
gh attestation verify <archive> --repo OlziYT/olzi-media-helper --signer-workflow OlziYT/olzi-media-helper/.github/workflows/verify.yml --source-digest <commit>
```

## Run the offline test

Extract the archive into a new directory. From inside the extracted folder, use Node.js 24 to run `node smoke-test.mjs fixtures`. This starts the companion on the loopback interface, checks pairing, access controls and shutdown, and exits. Empty engine files stand in for external programs. No media or website is required.

## Try the development page

This step requires a local toolbox development server at `http://127.0.0.1:3000`. It is optional. Only use media you have permission to download.

1. Run `node prepare-engines.mjs` to fetch the external engines listed in runtime-lock.json. The script checks the download hashes and prints the engine directory.
2. Run `./target/release/olzi-media-helper "<engine directory>" "<existing output directory>"`, replacing both paths.
3. Open the temporary link printed in your terminal. Keep the link private. Stop the companion with Ctrl+C after testing.

See LICENSE for evaluation rights and THIRD-PARTY.md in the archive for dependency notices. Report security issues privately as described in SECURITY.md.
