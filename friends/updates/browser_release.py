"""Prepare signed assets for an Edge dashboard deployment. No Cloudflare API calls."""
import argparse
import json
import msvcrt
from pathlib import Path
from tempfile import TemporaryDirectory

import artifacts as a
import distribution as d
import publish as p
import source


def release(phase, observed):
    source.account()
    job = p.PENDING
    if not job.exists():
        a.require(phase == "prepare", "No prepared release")
        with TemporaryDirectory(prefix="web-build-", dir=a.CACHE) as stage:
            p.prepare(Path(stage), True, browser=True)
    plan = json.loads((job / "plan.json").read_bytes())
    n, folder = plan["version"], job / "files"
    hashes = a.inventory(folder, n, d.public_key())
    a.require(hashes == plan["hashes"], "Pending release changed")
    a.require(plan["previous"] == a.check_file(a.stored(n - 1) / "channel.json"), "Previous manifest differs")
    d.static_config()
    for v, src in [(n - 1, a.stored(n - 1)), (n, folder)]:
        target = job / f"web-{v}"
        with TemporaryDirectory(prefix="verify-", dir=a.CACHE) as stage:
            expected = d.stage(src, v, d.public_key(), Path(stage))
        if not target.exists():
            d.stage(src, v, d.public_key(), target)
        d.verify_stage(target, expected)
        print(f"v{v} ({len(expected)} files plus _headers) {target / 'assets'}")
    print(f"before {plan['previous']} after {hashes['channel.json']}")
    if phase == "prepare":
        return
    required = plan["previous"] if phase == "draft" else hashes["channel.json"]
    a.require(observed == required, "Verify channel.json from Edge before continuing")
    if phase == "draft":
        source.sync(plan)
        a.require(d.prepare_draft(n, folder, hashes), "Already public, verify activation")
        print("Draft verified. Upload the new assets directory in Edge.")
        return
    a.require(phase == "finish" and source.clean() == plan["tip"], "Wrong release step")
    refs = source.remote(n)
    a.require(refs.get(source.MAIN) == refs.get("refs/tags/" + a.tag(n)) == plan["tip"], "Remote changed")
    if d.check_assets(n, hashes)[1]:
        d.gh("edit", a.tag(n), "--draft=false", "--verify-tag", "--prerelease")
    p.check(n, folder, browser=True)
    job.rename(a.CACHE / f"v{n}")
    print(f"Published {d.GITHUB}/releases/tag/{a.tag(n)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("phase", choices=["prepare", "draft", "finish"])
    parser.add_argument("--observed")
    args = parser.parse_args()
    a.CACHE.mkdir(exist_ok=True, parents=True)
    with (a.CACHE / "lock").open("a+b") as lock:
        lock.seek(0)
        msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        release(args.phase, args.observed)
