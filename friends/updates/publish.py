import argparse
import json
import msvcrt
from pathlib import Path
from tempfile import TemporaryDirectory

import artifacts as a
import distribution as d
import source

PENDING = a.CACHE / "pending"


def check(n, folder=None, *, browser=False):
    hashes = a.inventory(folder or a.stored(n), n, d.public_key())
    refs = source.remote(n)
    a.require(refs.get("refs/tags/" + a.tag(n)) == a.git("rev-parse", a.tag(n)), "Source tag mismatch")
    versions = d.editions()
    a.require(max(versions) == n and not versions[n], "GitHub has another release or draft")
    a.require(not d.check_assets(n, hashes)[1], "GitHub draft")
    if browser:
        return hashes
    d.verify_cdn(hashes)
    d.verify_site(n)
    print(f"Verified v{n} signature, GitHub tag, attachments, Cloudflare and website")
    return hashes


def prepare(work, live, *, browser=False):
    previous = a.current()
    n = previous + 1
    base = a.git("rev-parse", "HEAD")
    if live:
        a.require(source.clean() == base, "Check source")
        main = source.preflight(n, base)
    before = check(previous, browser=browser)
    a.require(not (a.CACHE / f"v{n}").exists(), "Release folder already exists")
    print(f"Building {previous} -> {n} ({'publish' if live else 'rehearsal'})")
    folder, paths = a.build(work, n, live)
    key = (work / a.KEY).read_bytes()
    stage = work / ".local/cloudflare"
    expected = d.stage(folder, n, key, stage)
    if browser:
        a.require(live, "Use the browser release entry point")
        d.static_config()
        d.verify_stage(stage, expected)
    else:
        d.wrangler(stage, expected)
    if not live:
        a.require(key.strip() != d.public_key().strip(), "Expected a temporary key")
        a.require(a.current() == previous and a.git("rev-parse", "HEAD") == base and
                  d.channel_hash() == before["channel.json"], "Baseline changed during rehearsal")
        print(f"Rehearsal OK, {len(expected)} CDN files. No tag, upload or production signature.")
        return
    a.require(source.clean() == base and key == d.public_key(), "Source changed during build")
    tip = source.version_commit(work, paths, n, base)
    source.audit(main, tip)
    job = work / ".local/job"
    job.mkdir()
    folder.rename(job / "files")
    plan = {"version": n, "main": main, "base": base, "tip": tip,
            "branch": a.git("branch", "--show-current"),
            "hashes": a.inventory(job / "files", n, key), "previous": before["channel.json"]}
    (job / "plan.json").write_text(json.dumps(plan, indent=2), encoding="utf-8")
    job.rename(PENDING)


def resume(work):
    plan = json.loads((PENDING / "plan.json").read_bytes())
    n = plan["version"]
    folder = PENDING / "files"
    hashes = a.inventory(folder, n, d.public_key())
    a.require(hashes == plan["hashes"], "Pending release changed")
    a.require(d.channel_hash() in (plan["previous"], hashes["channel.json"]), "Channel moved")
    stage = work / "delivery"
    expected = d.stage(folder, n, d.public_key(), stage)
    d.wrangler(stage, expected)
    source.sync(plan)
    d.deliver(stage, expected, folder, n, hashes, plan["previous"])
    print("Waiting for the website to select both downloads...")
    d.wait_for(lambda: d.verify_site(n), 480)
    check(n, folder)
    PENDING.rename(a.CACHE / f"v{n}")
    print(f"Release {n} complete. Original ZIP and signed assets archived.")


def main(mode):
    a.CACHE.mkdir(exist_ok=True, parents=True)
    with (a.CACHE / "lock").open("a+b") as lock:
        lock.seek(0)
        msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        if mode == "check":
            if PENDING.exists():
                print("Pending release found. Use -Publish to resume.")
            check(a.current())
            return
        live = mode == "publish"
        if live:
            source.account()
        with TemporaryDirectory(prefix="build-", dir=a.CACHE) as tmp:
            work = Path(tmp)
            if not PENDING.exists():
                prepare(work, live)
            elif not live:
                raise ValueError("Release in progress. Use -Publish to resume.")
            if live:
                resume(work)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["check", "rehearse", "publish"])
    main(parser.parse_args().mode)
