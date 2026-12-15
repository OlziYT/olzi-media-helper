"""Maintenance only. Compare against agent-config without installing or running it."""
import hashlib
import io
import json
from pathlib import Path
import re
import tarfile
import tomllib
from urllib.request import Request, urlopen


def fetch(url, limit):
    request = Request(url, headers={"User-Agent": "olzi-media-helper (https://github.com/OlziYT/olzi-media-helper)"})
    with urlopen(request, timeout=30) as response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("Unexpected upstream response size")
    return data


def check(archive, version):
    profiles = json.loads((Path(__file__).parent / "packaging/mcp-clients.json").read_bytes())
    # Read only the published schema and test snapshots in memory.
    def read(name):
        member = archive.getmember(f"agent-config-{version}/{name}")
        if not member.isfile() or member.size > 2_000_000:
            raise ValueError(f"Unexpected archive entry for {name}")
        return archive.extractfile(member).read().decode("utf-8")

    schema = json.loads(read("schema/agents.json"))
    agents = {item["id"]: item for item in schema["agents"]}
    changed = []
    for name, profile in profiles.items():
        surface = agents[name]["surfaces"]["mcp"]
        paths = surface["scopes"]["global"]["config_files"]
        example = read(f"tests/golden/mcp/{name}/empty_config_install.golden")
        content = example.rsplit("```text\n", 1)[1].split("\n```", 1)[0]
        config = (tomllib if name == "codex" else json).loads(content)
        server = config.get(profile["key"], {}).get("golden-server", {})
        if paths != ["~/" + profile["path"]] or not isinstance(server.get("command"), str) or not isinstance(server.get("args"), list):
            changed.append(name)
    if changed:
        raise SystemExit("Review MCP paths or stdio formats for " + ", ".join(changed))
    print(f"MCP configuration matches agent-config {version} for " + ", ".join(profiles))


if __name__ == "__main__":
    meta = json.loads(fetch("https://crates.io/api/v1/crates/agent-config", 2_000_000))
    if meta["crate"]["repository"] != "https://github.com/whit3rabbit/agent-config":
        raise SystemExit("Review the agent-config repository change")
    version = meta["crate"]["max_stable_version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Invalid agent-config version")
    release = next(item for item in meta["versions"] if item["num"] == version)
    data = fetch(f"https://static.crates.io/crates/agent-config/agent-config-{version}.crate", 8_000_000)
    if hashlib.sha256(data).hexdigest() != release["checksum"]:
        raise SystemExit("Invalid agent-config checksum")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        check(archive, version)
