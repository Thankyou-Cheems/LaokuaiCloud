import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import artifacts as a
import distribution as d
import source


class Publication(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_network_pin_rejects_drift(self):
        cache = self.root / "cache"
        cache.mkdir()
        for name in a.NOTICES | set(a.NETWORK):
            (cache / name).write_bytes(name.encode())
        project = self.root / "source"
        et = project / "friends/et"
        et.mkdir(parents=True)
        (et / "room.patch").write_bytes(b"rules\n")
        config = project / "friends/updates/easytier.json"
        config.parent.mkdir()
        pin = {"version": "2.7.2", "source": a.network_inputs(et),
               "files": {p.name: a.check_file(p) for p in cache.iterdir()}}
        config.write_text(json.dumps(pin), encoding="utf8")
        (et / "room.patch").write_bytes(b"rules\r\n")
        a.stage_network(project, cache)
        self.assertEqual((project / ".local/embedded272/laokuai-core.exe").read_bytes(),
                         b"laokuai-core.exe")
        (et / "room.patch").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "build inputs"):
            a.stage_network(project, cache)
        (et / "room.patch").write_bytes(b"rules\n")
        (cache / "laokuai-core.exe").write_bytes(b"different")
        with self.assertRaisesRegex(ValueError, "Unverified EasyTier"):
            a.stage_network(shutil.copytree(project / "friends", self.root / "new/friends").parent,
                            cache)
        del pin["files"]["Wintun.txt"]
        config.write_text(json.dumps(pin), encoding="utf8")
        with self.assertRaisesRegex(ValueError, "Incomplete EasyTier"):
            a.stage_network(project, cache)

    def test_only_static_assets(self):
        config = d.static_config()
        self.assertEqual(config["assets"]["directory"], "./assets")
        self.assertFalse({"main", "r2_buckets", "kv_namespaces"} & config.keys())
        config["main"] = "worker.js"
        with patch.object(Path, "read_bytes", return_value=json.dumps(config).encode()):
            with self.assertRaises(ValueError):
                d.static_config()

    def test_quota_and_unexpected_file(self):
        path = self.root / "assets/laokuai"
        path.mkdir(parents=True)
        (path.parent / "_headers").write_bytes((d.HERE / "headers.txt").read_bytes())
        asset = path / "v12-full.bin"
        asset.write_bytes(b"ok")
        expected = {asset.name: a.check_file(asset)}
        d.verify_stage(self.root, expected)
        with self.assertRaisesRegex(ValueError, "file limit"):
            d.verify_stage(self.root, dict.fromkeys(range(20000)))
        (path / ".env").touch()
        with self.assertRaisesRegex(ValueError, "Extra static"):
            d.verify_stage(self.root, expected)
        with asset.open("wb") as file:
            file.truncate(a.release.MAX + 1)
        with self.assertRaisesRegex(ValueError, "free limit"):
            a.check_file(asset)

    def test_skip_existing_upload_and_refuse_mismatch(self):
        name = a.archive(12)
        hashes = {name: "x", name + ".sha256": "y"}
        item = {"tagName": a.tag(12), "isPrerelease": True, "isDraft": True,
                "assets": [{"name": name, "digest": "sha256:x"}]}
        with patch.object(d, "gh", return_value=json.dumps(item)):
            self.assertEqual(d.check_assets(12, hashes, True), ({name + ".sha256"}, True))
            with self.assertRaisesRegex(ValueError, "digest"):
                d.check_assets(12, {name: "changed"}, True)

    def test_signed_backup_release(self):
        name = a.archive(13)
        files = [name, name + ".sha256", "channel.json", "v13-full.bin", "v13-from-12.bin"]
        hashes = dict.fromkeys(files, "a" * 64)
        record = dict(tagName=a.tag(13), isDraft=True, isPrerelease=True,
                      assets=[dict(name=x, digest="sha256:" + hashes[x]) for x in files])
        with patch.object(d, "gh", return_value=json.dumps(record)):
            self.assertEqual(d.check_assets(13, hashes), (set(), True))
            with self.assertRaises(ValueError):
                d.check_assets(13, {**hashes, "local.log": "wrong"})
            with self.assertRaises(ValueError):
                d.check_assets(13, {**hashes, "v13-full.bin": "wrong"})

    def test_bump_past_x64(self):
        paths = ("README.md", "friends/README.md", "friends/desktop/README.md",
                 "friends/desktop/使用说明.txt", "friends/desktop/Cargo.toml",
                 "friends/desktop/Cargo.lock", "friends/desktop/package.json",
                 "friends/desktop/package-lock.json")
        (self.root / a.DESKTOP).mkdir(parents=True)
        for name in paths:
            shutil.copyfile(a.ROOT / name, self.root / name)
        last = max(65, a.current() + 2)
        for n in range(a.current(), last):
            self.assertEqual(set(a.bump(self.root, n)), set(paths))
        self.assertIn(a.archive(last), (self.root / a.DESKTOP / "README.md").read_text(encoding="utf-8"))
        text = (self.root / a.DESKTOP / "使用说明.txt").read_text(encoding="utf-8")
        self.assertEqual(text.count(a.tag(last)), 2)

    def test_draft_retry_only_adds_missing_attachment(self):
        name = a.archive(12)
        hashes = {name: "x", name + ".sha256": "y"}
        with (patch.object(d, "editions", return_value={11: False, 12: True}),
              patch.object(d, "check_assets", side_effect=[({name + ".sha256"}, True), (set(), True)]),
              patch.object(d, "gh") as gh):
            self.assertTrue(d.prepare_draft(12, self.root, hashes))
            gh.assert_called_once_with("upload", a.tag(12), self.root / (name + ".sha256"))

    def test_resume_after_activation(self):
        events = []

        def activate(*args, **kwargs):
            events.append("deploy")

        def publish(*args):
            events.append("publish")
            if events.count("publish") == 1:
                raise OSError("interrupted")

        with (patch("builtins.print"),
              patch.object(d, "channel_hash", side_effect=lambda: "new" if "deploy" in events else "old"),
              patch.object(d, "wrangler", side_effect=activate),
              patch.object(d, "prepare_draft", return_value=True),
              patch.object(d, "gh", side_effect=publish),
              patch.object(d, "check_assets", return_value=(set(), False)),
              patch.object(d, "verify_cdn", side_effect=lambda *args: events.append("verify"))):
            args = (self.root, {}, self.root, 12, {"channel.json": "new"}, "old")
            with self.assertRaises(OSError):
                d.deliver(*args)
            d.deliver(*args)
        self.assertEqual(events, ["deploy", "verify", "publish", "verify", "publish"])

    def test_wrong_channel_stops_before_upload(self):
        with (patch.object(d, "channel_hash", return_value="unexpected"),
              patch.object(d, "prepare_draft") as draft):
            with self.assertRaises(ValueError):
                d.deliver(self.root, {}, self.root, 12, {"channel.json": "new"}, "old")
            draft.assert_not_called()

    def test_local_atomic_push_and_retry(self):
        repo = self.root / "client"
        remote = self.root / "origin.git"
        repo.mkdir()

        def run(*args, cwd=repo, **kwargs):
            self.assertTrue(Path(cwd).is_relative_to(self.root))
            self.assertEqual(args[0], "git")
            return a.run(*args, cwd=cwd, **kwargs)

        def git(*args):
            return run("git", *args, output=True)

        git("init", "-q", "-b", "work")
        git("init", "-q", "--bare", remote)
        git("remote", "add", "origin", remote.as_posix())
        git("config", "user.name", "Local Test")
        git("config", "user.email", "test@example.invalid")
        path = Path("friends/desktop/package.json")
        (repo / path).parent.mkdir(parents=True)
        (repo / path).write_text("11\n")
        git("add", "--", path)
        git("commit", "-q", "-m", "first")
        git("tag", a.tag(11))
        git("push", "-q", "origin", "HEAD:refs/heads/main", "refs/tags/" + a.tag(11))
        (repo / path).write_text("11 with changes\n")
        git("commit", "-qam", "client")
        base = git("rev-parse", "HEAD")
        work = self.root / "isolated"
        (work / ".local").mkdir(parents=True)
        (work / path).parent.mkdir(parents=True)
        (work / path).write_text("12\n")
        with (patch.object(source, "ROOT", repo), patch.object(source, "run", run),
              patch.object(source, "git", git), patch.object(source, "GITHUB", remote.with_suffix("").as_posix())):
            main = source.preflight(12, base)
            tip = source.version_commit(work, [path.as_posix()], 12, base)
            self.assertEqual(source.clean(), base)
            plan = dict(version=12, base=base, tip=tip, branch="work", main=main)
            source.sync(plan)
            source.sync(plan)
            self.assertEqual(source.clean(), tip)
            self.assertEqual(source.remote(12)["refs/tags/" + a.tag(12)], tip)
            self.assertEqual((repo / path).read_text(), "12\n")


if __name__ == "__main__":
    unittest.main()
