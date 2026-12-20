"""Pack a committed source tree and locked offline inputs, never local builds or credentials."""

import concurrent.futures
import re
import time
import urllib.request
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[2]
REGISTRY = "index.crates.io-1949cf8c6b5b557f"
CACHE = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry"
PREFIX = "cargo-home/registry"


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args])


def download(url):
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read()
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2**attempt)


def read_archive(spec):
    name, version = spec.split("@")
    key(name)
    if not re.fullmatch(r"[0-9A-Za-z.+-]+", version):
        raise ValueError("Bad crate version")
    file = f"{name}-{version}.crate"
    cached = CACHE / "cache" / REGISTRY / file
    if cached.is_file() and not cached.is_symlink():
        return file, cached.read_bytes()
    return file, download(f"https://static.crates.io/crates/{name}/{file}")


def read_records(pair):
    name, versions = pair
    rel = key(name)
    path = CACHE / "index" / REGISTRY / ".cache" / rel
    if path.is_file() and not path.is_symlink():
        raw = path.read_bytes()
        if raw.startswith(b"\x03\x02\x00\x00\x00"):
            fields = raw[5:].split(b"\0")[1:]
            records = dict(zip(fields[::2], fields[1::2]))
            if all(ver.encode() in records for ver in versions):
                return records
    raw = download(f"https://index.crates.io/{rel}")
    return {
        json.loads(line)["vers"].encode(): line for line in raw.splitlines() if line
    }


def key(name):
    if not re.fullmatch(r"[a-zA-Z0-9_-]+", name):
        raise ValueError("Bad crate name")
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def registry(z, locked, packages):
    # Only public crates.io index records are allowed. Never copy Cargo's home.
    idx = f"{PREFIX}/index/{REGISTRY}"
    z.writestr(
        idx + "/config.json",
        '{"dl":"https://static.crates.io/crates","api":"https://crates.io"}',
    )
    names = {}
    for p in locked:
        if "checksum" in p:
            names.setdefault(p["name"], {})[p["version"]] = p["checksum"]
    for spec, checksum in packages.items():
        name, version = spec.split("@")
        if checksum is None:
            # Other std targets need index metadata only, never their archives.
            names.setdefault(name, {}).setdefault(version, None)
            continue
        if names.setdefault(name, {}).setdefault(version, checksum) != checksum:
            raise ValueError(f"Lockfile changed for {spec}")
    required = [spec for spec, sha in packages.items() if sha]
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        for spec, (file, archive) in zip(required, pool.map(read_archive, required)):
            if hashlib.sha256(archive).hexdigest() != packages[spec]:
                raise ValueError(f"Checksum mismatch for {file}")
            z.writestr(f"{PREFIX}/cache/{REGISTRY}/{file}", archive, zipfile.ZIP_STORED)
        index = list(pool.map(read_records, names.items()))
    for (name, versions), records in zip(names.items(), index):
        rel = ".cache/" + key(name)
        data = bytearray(b'\x03\x02\x00\x00\x00etag: "offline"\0')
        for version, sha in versions.items():
            entry = records[version.encode()]
            meta = json.loads(entry)
            if (meta["name"], meta["vers"]) != (name, version) or (
                sha and meta["cksum"] != sha
            ):
                raise ValueError(f"Index mismatch for {name}")
            data.extend(version.encode() + b"\0" + entry + b"\0")
        z.writestr(f"{idx}/{rel}", data)


def pack(output):
    rev = git("rev-parse", "HEAD").decode().strip()
    if git("status", "--porcelain", "--untracked-files=no"):
        raise SystemExit("Commit source changes before packing")
    with zipfile.ZipFile(
        io.BytesIO(git("archive", "--format=zip", rev))
    ) as src, zipfile.ZipFile(output, "x", zipfile.ZIP_DEFLATED) as z:
        inputs = []
        for f in src.infolist():
            name = f.filename
            if f.is_dir() or not (
                name
                in (
                    "Cargo.toml",
                    "Cargo.lock",
                    "build.rs",
                    "installer/TrafficLimit.nsi",
                    "tests/accounting.rs",
                    "tool/relay/env.sh",
                    "assets/traffic_limit.ico",
                    "assets/brand/traffic_limit_animated.svg",
                    "assets/fonts/Manrope-Regular.ttf",
                    "assets/fonts/Manrope-SemiBold.ttf",
                    "assets/fonts/Manrope-Bold.ttf",
                    "assets/fonts/Manrope-Medium.ttf",
                    "assets/fonts/Manrope-ExtraBold.ttf",
                    "assets/fonts/MaterialIcons-LICENSE.txt",
                    "assets/fonts/OFL.txt",
                    "third_party/WinDivert/LICENSE",
                    "third_party/WinDivert/x64/WinDivert.dll",
                    "third_party/WinDivert/x64/WinDivert64.sys",
                )
                or name.startswith("src/")
                and name.endswith(".rs")
                or name in ("ui/index.html", "ui/app.js", "ui/style.css")
            ):
                continue
            if f.external_attr >> 28 == 10:
                raise ValueError(f"Symlink {name}")
            content = src.read(name)
            inputs.append(hashlib.sha256(content).hexdigest() + "  " + name + "\n")
            z.writestr(name, content)
        z.writestr("revision.txt", rev + "\n")
        z.writestr("inputs.sha256", "".join(inputs))
        for file in ("relay-packages.json", "build.sh"):
            z.writestr(file, src.read("tool/relay/" + file))
        registry(
            z,
            tomllib.loads(src.read("Cargo.lock").decode())["package"],
            json.loads(src.read("tool/relay/crates.json")),
        )
    print(rev, output, Path(output).stat().st_size)


if __name__ == "__main__":
    pack(sys.argv[1])
