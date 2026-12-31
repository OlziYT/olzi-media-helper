"""Build a narrow Cargo.lock patch without compiling any dependency."""

import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def targets(report):
    findings = report["vulnerabilities"]["list"]
    packages = [item["package"] for item in findings]
    packages += [item["package"] for item in report["warnings"].get("yanked", [])]
    if not packages or any(p["source"] != REGISTRY for p in packages):
        raise ValueError("No actionable crates.io finding. Inspect the audit log.")
    for item in findings:
        print(item["advisory"]["id"], item["advisory"]["title"])
    return sorted({f'{p["name"]}@{p["version"]}' for p in packages})


def patch_lock(original, resolved):
    """Keep the original graph, including unrelated platform-specific resolutions."""
    before = tomllib.loads(original)["package"]
    after = tomllib.loads(resolved)["package"]
    blocks = original.split("[[package]]")
    if len(blocks) != len(before) + 1:
        raise ValueError("Unexpected Cargo.lock format")
    for i, (old, new) in enumerate(zip(before, after, strict=True), 1):
        if (old["name"], old.get("source")) != (new["name"], new.get("source")):
            raise ValueError("The package set changed. Manual review required.")
        if old["version"] == new["version"]:
            if old.get("checksum") != new.get("checksum"):
                raise ValueError("Checksum changed without a version change")
            continue
        v1, v2 = old["version"], new["version"]
        if not (old["source"] == REGISTRY and
                all(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", v) for v in (v1, v2)) and
                v1.rsplit(".", 1)[0] == v2.rsplit(".", 1)[0] and
                int(v1.split(".")[2]) < int(v2.split(".")[2]) and
                re.fullmatch("[0-9a-f]{64}", new["checksum"])):
            raise ValueError(f"Manual review required for {old['name']} {v1} -> {v2}")
        for key in ("version", "checksum"):
            blocks[i] = blocks[i].replace(f'{key} = "{old[key]}"', f'{key} = "{new[key]}"', 1)
    return "[[package]]".join(blocks)


def main(tool):
    lock = Path("Cargo.lock")
    original = lock.read_text()
    audit = [tool, "audit", "--deny", "yanked"]
    result = subprocess.run([*audit, "--json"], stdout=subprocess.PIPE)
    if result.returncode == 0:
        print("No blocking RustSec findings.")
        return
    if result.returncode != 1:
        result.check_returncode()
    packages = targets(json.loads(result.stdout))
    print("Updating", *packages, flush=True)
    try:
        subprocess.run(["cargo", "update", *[arg for p in packages for arg in ("-p", p)]],
                       check=True)
        candidate = patch_lock(original, lock.read_text())
        if candidate == original:
            raise ValueError("Cargo found no compatible patch")
        lock.write_text(candidate, newline="\n")
        # Cargo validates every locked requirement. This does not run build scripts.
        subprocess.run(["cargo", "tree", "--locked", "--depth", "0"], check=True)
        subprocess.run([*audit, "--no-fetch"], check=True)
    except Exception:
        lock.write_text(original, newline="\n")
        raise


if __name__ == "__main__":
    main(sys.argv[1])
