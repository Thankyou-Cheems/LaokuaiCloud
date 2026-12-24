import datetime
import json
import os
from pathlib import Path
import re
import sys
import tempfile
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

REPO = "Thankyou-Cheems/LaokuaiCloud"
RELEASES = "https://github.com/" + REPO + "/releases"
API = "https://api.github.com/repos/" + REPO + "/releases?per_page=100"
HEADERS = {"User-Agent": "Laokuai-Website", "Accept": "application/vnd.github+json"}
TAG = re.compile(r"v\d+\.\d+\.\d+(?:-friends\.(\d+))?")
ZIP = re.compile(r"Laokuai(?:-Friends)?(?:-(?:v?\d+(?:\.\d+)*))?-win(?:dows)?-x64\.zip", re.I)


def latest(items):
    options = []
    for row in items:
        tag = row.get("tag_name", "")
        match = TAG.fullmatch(tag)
        if not match or row.get("draft") or not row.get("published_at"):
            continue
        timestamp = datetime.datetime.strptime(row["published_at"], "%Y-%m-%dT%H:%M:%SZ")
        for asset in row["assets"]:
            name = asset.get("name", "")
            url = f"{RELEASES}/download/{tag}/{name}"
            if not ZIP.fullmatch(name) or asset.get("browser_download_url") != url:
                continue
            if asset.get("state") != "uploaded" or not isinstance(asset.get("size"), int) or asset["size"] <= 0:
                continue
            edition = match.group(1)
            number = re.fullmatch(r"Laokuai-Friends-(\d+)-win-x64\.zip", name, re.I)
            if number and edition and int(number.group(1)) != int(edition):
                continue
            version = ("测试版 " + edition.zfill(2)) if edition else ("预发布 " if row.get("prerelease") else "") + tag
            options.append((timestamp, tag, name, version, url, asset["size"]))
    if not options:
        raise ValueError("no compatible release")
    return max(options, key=lambda o: (o[0], o[1], o[2]))


def download_exists(url, size):
    with urlopen(Request(url, method="HEAD", headers={"User-Agent": HEADERS["User-Agent"]}), timeout=16) as r:
        dest = urlsplit(r.url)
        if (r.status != 200 or dest.scheme != "https" or
                dest.hostname not in {"github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"} or
                int(r.headers.get("Content-Length", 0)) != size):
            raise ValueError("unavailable asset")


def mirror(rows, item):
    _, tag, name, _, _, _ = item
    expected = next((a.get("digest") for r in rows if r.get("tag_name") == tag
                     for a in r.get("assets", []) if a.get("name") == name), None)
    if not expected or not re.fullmatch(r"sha256:[0-9a-f]{64}", expected):
        return None
    url = "https://updates.ruikang.wang/laokuai/" + name
    headers = {"User-Agent": HEADERS["User-Agent"]}
    try:
        with urlopen(Request(url + ".sha256", headers=headers), timeout=6) as r:
            if (r.status != 200 or r.url != url + ".sha256" or
                    r.read(256).decode("ascii").strip().split() != [expected[7:], name]):
                return None
        with urlopen(Request(url, method="HEAD", headers=headers), timeout=6) as r:
            if r.status == 200 and r.url == url and r.headers.get_content_type() == "application/zip":
                return url
    except (OSError, ValueError):
        return None


def render(template, item, alternate=None):
    _, tag, _, version, url, size = item
    for k, value in {"URL": url, "VERSION": version, "NOTES": RELEASES + "/tag/" + tag,
                     "SECONDARY": alternate or RELEASES, "LABEL": "备用下载" if alternate else "版本记录",
                     "SIZE": f"{size / 1048576:.1f} MiB"}.items():
        template = template.replace("@@" + k + "@@", value)
    if "@@" in template or template.count(url) != 1:
        raise ValueError("template mismatch")
    return template.encode("utf-8")


def update(path, rows, validate=download_exists):
    item = latest(rows)
    output = render(Path(__file__).with_name("index.template.html").read_text(encoding="utf-8"), item, mirror(rows, item))
    if path.is_file() and path.read_bytes() == output:
        return "current " + item[1]
    validate(item[4], item[5])
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        scratch = Path(tmp.name)
        try:
            tmp.write(output)
            tmp.flush()
            os.fsync(tmp.fileno())
            tmp.close()
            scratch.chmod(0o644)
            os.replace(scratch, path)
        finally:
            scratch.unlink(missing_ok=True)
    return "published " + item[1]


def sync(path):
    with urlopen(Request(API, headers=HEADERS), timeout=15) as r:
        if r.status != 200 or r.url != API:
            raise ValueError("release endpoint")
        rows = json.loads(r.read(4_000_000))
    return update(path, rows)


if __name__ == "__main__":
    try:
        print(sync(Path(sys.argv[1]) / "index.html"))
    except Exception as exc:
        print("Release refresh failed:", type(exc).__name__, getattr(exc, "code", ""), file=sys.stderr)
        sys.exit(1)
