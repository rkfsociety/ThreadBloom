import hashlib
import json
import os
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import publish_release


class PublishTests(unittest.TestCase):
    def exercise(self, valid=True, current=True):
        calls = []
        release = {"tag_name": "v1.2.0", "draft": True, "assets": []}
        old = {"tag_name": "v1.1.0", "draft": False, "assets": []}

        def fake_run(*args, check=True):
            calls.append(args)
            output, code = "", 0
            if args[:2] == ("gh", "api") and args[2].endswith("/commits/main"):
                output = "abc" if current else "newer"
            elif args[:3] == ("gh", "release", "view"):
                code = 1
            elif args[:3] == ("gh", "release", "create"):
                release["assets"] = [{"name": "ThreadBloom.apk", "state": "uploaded", "digest": "sha256:" + hashlib.sha256(b"test" if valid else b"wrong").hexdigest()}]
            elif args[:3] == ("gh", "release", "edit"):
                release["draft"] = False
            elif args[:2] == ("gh", "api") and "--paginate" in args:
                output = json.dumps([[release, old]])
            elif args[:3] == ("git", "ls-remote", "--tags"):
                output = "123 refs/tags/v1.1.0\n456 refs/tags/v1.2.0"
            return SimpleNamespace(stdout=output, returncode=code)

        cwd = os.getcwd()
        with tempfile.TemporaryDirectory() as directory:
            try:
                os.chdir(directory)
                apk = Path("artifacts/android-apk/ThreadBloom.apk")
                apk.parent.mkdir(parents=True)
                apk.write_bytes(b"test")
                with patch.dict(os.environ, {"GH_REPO": "test/repo", "GITHUB_SHA": "abc",
                                             "RELEASE_VERSION": "1.2.0", "SIGNING_MODE": "production"}):
                    with patch.object(publish_release, "run", fake_run):
                        if valid:
                            publish_release.main()
                        else:
                            with self.assertRaises(RuntimeError):
                                publish_release.main()
            finally:
                os.chdir(cwd)
        return calls

    def test_cleanup_follows_publication(self):
        calls = self.exercise()
        edit = next(i for i, c in enumerate(calls) if c[:3] == ("gh", "release", "edit"))
        delete = next(i for i, c in enumerate(calls) if c[:3] == ("gh", "release", "delete"))
        self.assertLess(edit, delete)
        self.assertIn(("git", "push", "origin", ":refs/tags/v1.1.0"), calls)

    def test_invalid_asset_never_deletes(self):
        calls = self.exercise(valid=False)
        self.assertFalse(any(c[:3] == ("gh", "release", "delete") for c in calls))

    def test_superseded_build_does_not_publish(self):
        calls = self.exercise(current=False)
        self.assertEqual(len(calls), 1)


if __name__ == "__main__":
    unittest.main()
