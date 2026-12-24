from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from update import latest, update, RELEASES, mirror, render
from unittest.mock import patch


def release(n, minute):
    tag = "v0.1.0-friends." + str(n)
    name = f"Laokuai-Friends-{n:02}-win-x64.zip"
    return {"tag_name": tag, "published_at": f"2026-12-22T08:{minute:02}:19Z",
            "draft": False, "prerelease": True, "assets": [
                {"name": name+".sha256", "size": 101, "state": "uploaded"},
                {"name": name, "size": 15166931, "state": "uploaded",
                 "browser_download_url": RELEASES + "/download/" + tag + "/" + name}]}


class TestUpdate(unittest.TestCase):
    def test_mirror_requires_digest_and_live_zip(self):
        row = release(11,35)
        item = latest([row])
        self.assertIsNone(mirror([row],item))
        row["assets"][1]["digest"] = "sha256:" + "a"*64
        with patch("update.urlopen") as request:
            resp = request.return_value.__enter__.return_value
            base = "https://updates.ruikang.wang/laokuai/" + item[2]
            resp.status = 200
            resp.url = base + ".sha256"
            resp.read.return_value = b"mismatch"
            self.assertIsNone(mirror([row],item))
            resp.read.return_value = ("a"*64+"  "+item[2]).encode()
            resp.headers.get_content_type.return_value = "application/zip"
            def select(req, timeout):
                resp.url = req.full_url
                return request.return_value
            request.side_effect = select
            self.assertEqual(mirror([row],item),base)
            html=render("@@URL@@ @@SECONDARY@@ @@LABEL@@", item, base)
            self.assertIn(base.encode(),html)
            self.assertIn(item[4].encode(),html)

    def test_unsorted(self):
        self.assertEqual(latest([release(9,11),release(8,5),release(10,34)])[1], "v0.1.0-friends.10")

    def test_filter(self):
        for patch in ({"state": "new"}, {"size": 0}, {"browser_download_url": "https://invalid.example/"},
                      {"name": "Laokuai-Friends-11-win-x64.zip.sha256"}):
            item = release(11, 35)
            item["assets"][-1].update(patch)
            self.assertEqual(latest([item, release(10,34)])[3], "测试版 10")
        with self.assertRaises(ValueError):
            latest([{**release(12,38),"draft":True}])

    def test_failure_keeps_valid_page(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "index.html"
            def down(*_):
                raise TimeoutError()
            update(path, [release(10, 34)], lambda *_:None)
            before = path.read_bytes()
            self.assertIn(b"10-win-x64.zip",before)
            self.assertNotIn(b"@@",before)
            self.assertIn("current",update(path,[release(10,34)],down))
            with self.assertRaises(TimeoutError):
                update(path,[release(11,35)],down)
            with self.assertRaises(ValueError):
                update(path,[],down)
            self.assertEqual(path.read_bytes(),before)
            update(path,[release(11,35)],lambda *_:None)
            self.assertIn(b"11-win-x64.zip",path.read_bytes())
            self.assertNotIn(b"10-win-x64.zip",path.read_bytes())


if __name__ == "__main__":
    unittest.main()
