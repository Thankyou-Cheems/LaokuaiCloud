import base64
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import zipfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
import release

ROOT = release.ROOT
LOCAL = ROOT / ".local"
CACHE = LOCAL / "publisher"
DESKTOP = Path("friends/desktop")
KEY = DESKTOP / "src/update-public.txt"
FIRST = 11
BOOTSTRAP = "d55ab50a1d54cf545498c7bb7094a97d54c0f7fe576a6e0df130a8d5b1252561"
NOTICES = {"Wintun.txt", "EasyTier-dependencies.txt", "GPL-3.0.txt", "LGPL-3.0.txt"}
CONTENTS = NOTICES | {"Laokuai.exe", "SpeexDSP.txt", "使用说明.txt", "THIRD-PARTY.txt"}
NETWORK = ("laokuai-core.exe", "laokuai-cli.exe", "wintun.dll")
SECRET = re.compile(
    rb"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{35,}|github_pat_[A-Za-z0-9_]{45,}"
    rb"|AKIA[0-9A-Z]{16}|ET_NETWORK_SECRET=[a-zA-Z0-9_-]{12,}|lk-(?:group|owner)-v1:[a-zA-Z0-9_-]{16,}"
    rb'|(?i:(?:group|owner|device|apikey|api_key|token|secret|password)"\s*:\s*"[a-z0-9_-]{40,}")'
)


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def run(*args, cwd=ROOT, output=False, **extra):
    result = subprocess.run(args, cwd=cwd, check=True, env={**os.environ, **extra},
                            stdout=subprocess.PIPE if output else None, stdin=subprocess.DEVNULL)
    if output:
        return result.stdout.decode("utf-8").strip()


def git(*args):
    return run("git", *args, output=True)


def archive(n):
    return f"Laokuai-Friends-{n:02}-win-x64.zip"


def tag(n):
    return f"v0.1.0-friends.{n}"


def stored(n):
    return LOCAL / "update-dist/laokuai" if n == FIRST else CACHE / f"v{n}/files"


def current():
    data = json.loads((ROOT / DESKTOP / "package.json").read_bytes())
    return int(re.fullmatch(r"0\.1\.0-beta\.(\d+)", data["version"])[1])


def bump(work, n):
    old = f"0.1.0-beta.{n}"
    edits = {
        Path("README.md"): [(f"预发布版 {n}]", 1), (tag(n), 1)],
        Path("friends/README.md"): [(f"好友联机 {n}\n", 1)],
        DESKTOP / "README.md": [(f"# 唠蒯 {n} ·", 1), (archive(n), 1)],
        DESKTOP / "使用说明.txt": [(f"测试版 {n}\n", 1), (tag(n), 2)],
        DESKTOP / "Cargo.toml": [(f'version = "{old}"', 1)],
        DESKTOP / "Cargo.lock": [(f'name = "laokuai"\nversion = "{old}"', 1)],
        DESKTOP / "package.json": [(f'"version": "{old}"', 1)],
        DESKTOP / "package-lock.json": [(f'"version": "{old}"', 2)],
    }
    for path, rules in edits.items():
        file = work / path
        data = file.read_text(encoding="utf-8")
        for pattern, count in rules:
            require(data.count(pattern) == count, f"Check version in {path}")
            data = data.replace(pattern, pattern.replace(str(n), str(n + 1), 1))
        file.write_text(data, encoding="utf-8", newline="\n")
    return [p.as_posix() for p in edits]


def signed(raw, public):
    doc = json.loads(raw)
    payload = base64.b64decode(doc["payload"], validate=True)
    key = Ed25519PublicKey.from_public_bytes(base64.b64decode(public.strip(), validate=True))
    key.verify(base64.b64decode(doc["signature"], validate=True), release.PREFIX + payload)
    entry = json.loads(payload)
    require(entry["channel"] == release.CHANNEL, "Wrong channel")
    return entry


def check_file(path):
    require(path.is_file() and not path.is_symlink() and 0 < path.stat().st_size <= release.MAX,
            f"Not a regular file within the free limit: {path.name}")
    return release.digest(path.read_bytes())


def inventory(folder, n, public):
    entry = signed((folder / "channel.json").read_bytes(), public)
    require(entry["version"] == n, "Signed version mismatch")
    blobs = {f"v{n}-full.bin": entry["full"]}
    for patch in entry["deltas"]:
        base = patch["from"]
        require(isinstance(base, int) and 0 < base < n, "Invalid delta base")
        blobs[f"v{n}-from-{base}.bin"] = patch["blob"]
    names = {"channel.json", archive(n), archive(n) + ".sha256", *blobs}
    require({p.name for p in folder.iterdir()} == names, f"Unexpected assets for {n}")
    hashes = {name: check_file(folder / name) for name in names}
    for name, blob in blobs.items():
        require(hashes[name] == blob["sha256"] and (folder / name).stat().st_size == blob["size"],
                f"Changed blob {name}")
    exe = release.from_zip(folder / archive(n))
    checksum = (folder / (archive(n) + ".sha256")).read_bytes()
    require(checksum.split() == [hashes[archive(n)].encode(), archive(n).encode()], "Invalid checksum file")
    require(entry["sha256"] == release.digest(exe) and entry["size"] == len(exe), "Wrong executable")
    if n == FIRST:
        require(hashes[archive(n)] == BOOTSTRAP, "Original 11 ZIP required")
    return hashes


def audit_zip(local, n):
    with zipfile.ZipFile(local / archive(n)) as z:
        require(set(z.namelist()) == CONTENTS and len(z.namelist()) == len(CONTENTS), "ZIP allowlist")
        for name in CONTENTS:
            data = z.read(name)
            require(data == (local / f"friends{n:02}" / name).read_bytes(), f"Wrong ZIP entry {name}")
            require(not SECRET.search(data), f"Review sensitive data in {name}")
        for name in NETWORK:
            require((local / "embedded272" / name).read_bytes() in z.read("Laokuai.exe"), name)


def network_inputs(folder):
    return {
        p.relative_to(folder).as_posix(): release.digest(p.read_bytes().replace(b"\r\n", b"\n"))
        for p in folder.rglob("*") if p.is_file() and p.name != "README.md"
    }


def stage_network(work, cache):
    pin = json.loads((work / "friends/updates/easytier.json").read_bytes())
    require(pin["version"] == "2.7.2" and pin["source"] == network_inputs(work / "friends/et"),
            "Review changed EasyTier build inputs")
    require(set(pin["files"]) == NOTICES | set(NETWORK), "Incomplete EasyTier pin")
    target = work / ".local/embedded272"
    target.mkdir(parents=True)
    for name, expected in pin["files"].items():
        path = cache / name
        require(check_file(path) == expected, f"Unverified EasyTier file: {name}")
        shutil.copyfile(path, target / name)
        require(check_file(target / name) == expected, f"Changed EasyTier file: {name}")


def snapshot(work, n):
    paths = git("ls-files", "-z", "--", "README.md", "friends").rstrip("\0").split("\0")
    for name in paths:
        path = ROOT / name
        require(path.is_file() and not path.is_symlink(), f"Unexpected source {name}")
        (work / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, work / name)
    local = work / ".local"
    stage_network(work, LOCAL / "embedded272")
    source = LOCAL / "packages/speexdsp-1.2.1.tar.gz"
    (local / "packages").mkdir()
    shutil.copyfile(source, local / "packages" / source.name)
    return bump(work, n)


def rust_test(work, folder, cdn=False):
    run("cargo", "test", "--locked", "--release", "update::tests::real_release",
        "--", "--ignored", "--nocapture", cwd=work / DESKTOP, LK_TEST_DIST=str(folder),
        **({"LK_TEST_CDN": "1"} if cdn else {}))


def build(work, n, live):
    paths = snapshot(work, n - 1)
    local = work / ".local"
    trial = None
    if not live:
        trial = release.Ed25519PrivateKey.generate()
        (work / KEY).write_text(release.b64(trial.public_key().public_bytes_raw()) + "\n", encoding="ascii")
    previous = list(range(n - 1, max(FIRST - 1, n - 4), -1))
    for old in previous:
        inventory(stored(old), old, (ROOT / KEY).read_bytes())
        path = stored(old) / archive(old)
        for file in (path, path.with_suffix(".zip.sha256")):
            shutil.copyfile(file, local / file.name)
        out = local / f"friends{old:02}"
        out.mkdir()
        (out / "Laokuai.exe").write_bytes(release.from_zip(path))
    run("pwsh", "-NoProfile", "-NonInteractive", "-File", "./package.ps1", "-UsePinnedNetwork",
        cwd=work / DESKTOP)
    audit_zip(local, n)
    dist = local / "dist"
    release.package(release.keypair(False) if live else trial, n, previous, dist, local)
    folder = dist / "laokuai"
    inventory(folder, n, (work / KEY).read_bytes())
    require((folder / f"v{n}-from-{n-1}.bin").is_file(), "No smaller delta from the previous release")
    rust_test(work, folder)
    return folder, paths
