import json
from pathlib import Path
import re
import shutil
import time
from urllib.request import Request, urlopen

import release
from artifacts import (FIRST, KEY, LOCAL, ROOT, archive, check_file, inventory,
                       require, run, stored, tag)

REPO = "Thankyou-Cheems/LaokuaiCloud"
GITHUB = "https://github.com/" + REPO
DOMAIN = "updates.ruikang.wang"
CDN = f"https://{DOMAIN}/laokuai/"
SITE = "https://voice.ruikang.wang/"
HERE = Path(__file__).resolve().parent


def public_key():
    return (ROOT / KEY).read_bytes()


def static_config():
    config = json.loads((HERE / "wrangler.jsonc").read_bytes())
    expected = {
        "name": "laokuai-updates", "compatibility_date": "2026-12-20",
        "workers_dev": False, "preview_urls": False,
        "assets": {"directory": "../../.local/update-dist", "html_handling": "none",
                   "not_found_handling": "none"},
        "routes": [{"pattern": DOMAIN, "custom_domain": True}],
    }
    require(config == expected, "Only the approved static asset project can be deployed")
    config["assets"]["directory"] = "./assets"
    return config


def stage(folder, n, key, work):
    assets = work / "assets"
    files = assets / "laokuai"
    files.mkdir(parents=True)
    (assets / "_headers").write_bytes((HERE / "headers.txt").read_bytes())
    expected = {}
    for version in range(FIRST, n + 1):
        src = folder if version == n else stored(version)
        hashes = inventory(src, version, key if version == n else public_key())
        if version != n:
            if version > FIRST:
                record = json.loads((src.parent / "plan.json").read_bytes())
                require(record["hashes"] == hashes, f"History changed: v{version}")
            del hashes["channel.json"]
        require(not expected.keys() & hashes.keys(), "Immutable path collision")
        require(len(expected) + len(hashes) + 1 <= 20000, "Free file limit exceeded")
        for name in hashes:
            shutil.copyfile(src / name, files / name)
        expected.update(hashes)
    verify_stage(work, expected)
    return expected


def verify_stage(work, expected):
    folder = work / "assets"
    paths = list(folder.rglob("*"))
    require(len(expected) + 1 <= 20000, "Free file limit exceeded")
    require(not folder.is_symlink() and not folder.is_junction(), "Unexpected asset root")
    require(all(not p.is_symlink() and not p.is_junction() for p in paths), "Linked asset")
    require({p.relative_to(folder).as_posix() for p in paths} ==
            {"_headers", "laokuai", *("laokuai/" + name for name in expected)}, "Extra static files")
    require((folder / "_headers").read_bytes() == (HERE / "headers.txt").read_bytes(), "Headers changed")
    for name, sha in expected.items():
        require(check_file(folder / "laokuai" / name) == sha, f"Corrupt stage: {name}")


def wrangler(work, expected, *, deploy=False):
    verify_stage(work, expected)
    config = work / "wrangler.json"
    config.write_text(json.dumps(static_config()), encoding="utf-8")
    base = Path(json.loads((LOCAL / "publisher-tools.json").read_bytes())["wrangler"])
    cli = base / "node_modules/wrangler/bin/wrangler.js"
    run("node", cli, "deploy", "--config", config, *([] if deploy else ["--dry-run"]),
        cwd=work, npm_config_prefix=str(base))


def get(url, limit=release.MAX):
    req = Request(url, headers={"User-Agent": "LaokuaiPublisher", "Cache-Control": "no-cache"})
    with urlopen(req, timeout=60) as response:
        require(response.status == 200 and response.url == url, "Unexpected download response")
        data = response.read(limit + 1)
        require(0 < len(data) <= limit, "Invalid response size")
        return data


def channel_hash():
    return release.digest(get(CDN + "channel.json", 65536))


def verify_cdn(hashes):
    for name, sha in hashes.items():
        require(release.digest(get(CDN + name)) == sha, f"CDN mismatch: {name}")
    print(f"CDN verified: {len(hashes)} files")


def verify_site(n):
    page = get(SITE, 1024 * 1024).decode("utf-8")
    name = archive(n)
    require(f"{GITHUB}/releases/download/{tag(n)}/{name}" in page and CDN + name in page,
            "Website has not selected both downloads yet")


def wait_for(check, seconds):
    deadline = time.monotonic() + seconds
    while True:
        try:
            return check()
        except (OSError, ValueError):
            if time.monotonic() >= deadline:
                raise
            time.sleep(10)


def gh(*args):
    return run("gh", "release", *args, "--repo", REPO, output=True)


def editions():
    rows = json.loads(gh("list", "--limit", "100", "--json", "tagName,isDraft"))
    return {int(match[1]): row["isDraft"] for row in rows
            if (match := re.fullmatch(r"v0\.1\.0-friends\.(\d+)", row["tagName"]))}


def check_assets(n, hashes, allow_missing=False):
    item = json.loads(gh("view", tag(n), "--json", "tagName,isDraft,isPrerelease,assets"))
    require(item["tagName"] == tag(n) and item["isPrerelease"], "Unexpected release type")
    needed = {archive(n), archive(n) + ".sha256"}
    if n >= 13:
        needed.update({"channel.json", f"v{n}-full.bin"})
        needed.update(name for name in hashes if re.fullmatch(rf"v{n}-from-[0-9]+\.bin", name))
        require(set(hashes) == needed, "Invalid signed release inventory")
    for asset in item["assets"]:
        name = asset["name"]
        require(name in needed and asset["digest"] == "sha256:" + hashes[name],
                f"Unexpected GitHub attachment or digest: {name}")
        needed.remove(name)
    require(not needed or (allow_missing and item["isDraft"]), "Missing GitHub assets")
    return needed, item["isDraft"]


def prepare_draft(n, folder, hashes):
    versions = editions()
    require(max(versions) <= n and n - 1 in versions and not versions[n - 1], "GitHub release drift")
    if n not in versions:
        notes = HERE / "notes" / f"{n}.md"
        changes = notes.read_text(encoding="utf-8").strip() + "\n\n" if notes.is_file() else ""
        gh("create", tag(n), "--draft", "--verify-tag", "--prerelease",
           "--title", f"唠蒯 · 好友联机测试版 {n:02}",
           "--notes", changes + f"Windows x64 测试版 {n:02}。11 版起可在客户端左上角检查更新，退出程序后安装。"
           "10 版及更早版本请手动下载 ZIP，退出旧版后解压到新目录。保留原来的设备身份。"
           "\n\n[官网及备用下载](https://voice.ruikang.wang/) · "
           f"[使用说明]({GITHUB}/blob/{tag(n)}/friends/desktop/使用说明.txt)")
    missing, _ = check_assets(n, hashes, allow_missing=True)
    if missing:
        gh("upload", tag(n), *(folder / name for name in sorted(missing)))
    return check_assets(n, hashes)[1]


def deliver(work, expected, folder, n, hashes, previous):
    before = channel_hash()
    require(before in (previous, hashes["channel.json"]), "Unexpected live manifest")
    draft = prepare_draft(n, folder, hashes)
    if before == previous:
        require(channel_hash() == previous, "Channel changed while uploading")
        wrangler(work, expected, deploy=True)
    def activated():
        require(channel_hash() == hashes["channel.json"], "Waiting for CDN activation")
    wait_for(activated, 210)
    verify_cdn(hashes)
    if draft:
        gh("edit", tag(n), "--draft=false", "--verify-tag", "--prerelease")
    require(not check_assets(n, hashes)[1], "Release is still a draft")
    print(f"Published {GITHUB}/releases/tag/{tag(n)}")
