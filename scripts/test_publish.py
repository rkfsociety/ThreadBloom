import contextlib
import hashlib
import io
import json
import os
import subprocess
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


APK_BYTES = b"threadbloom-test-apk"
GOOD_DIGEST = "sha256:" + hashlib.sha256(APK_BYTES).hexdigest()
STALE_DIGEST = "sha256:" + hashlib.sha256(b"stale-bytes").hexdigest()


class FakeGitHub:
    """In-memory stand-in for the gh CLI: no network, no GitHub API access."""

    # Single source of truth for the superseded-guard in publish_release.main:
    # the mocked commits/main head and the tests' GITHUB_SHA must stay equal,
    # otherwise main() early-returns with "Skipping superseded main commit".
    HEAD_SHA = "abc"

    def __init__(self):
        self.calls = []
        self.releases = {}  # tag -> {"draft": bool, "assets": [asset dicts]}
        self.tags = {"v1.1.0", "v1.2.0"}
        self.stale_upload = False
        self.digest_override = None  # test hook: force a digest case/format variant
        self._next_id = 0

    def _add_asset(self, tag, path):
        self._next_id += 1
        digest = STALE_DIGEST if self.stale_upload else \
            "sha256:" + hashlib.sha256(Path(path).read_bytes()).hexdigest()
        if self.digest_override is not None:
            # Test hook: force a specific digest spelling/case on the asset.
            digest = self.digest_override
        self.releases[tag]["assets"].append(
            {"id": self._next_id, "name": Path(path).name, "state": "uploaded", "digest": digest})

    def __call__(self, *args, check=True):
        args = tuple(args)
        self.calls.append(tuple(args))
        code, output = 0, ""
        if args[:2] == ("gh", "api") and args[-2:] == ("-X", "DELETE"):
            asset_id = int(args[2].rsplit("/", 1)[1])
            for rel in self.releases.values():
                rel["assets"] = [a for a in rel["assets"] if a["id"] != asset_id]
        elif args[:2] == ("gh", "api") and "--paginate" in args:
            output = json.dumps([[{"tag_name": tag, "draft": r["draft"],
                                   "prerelease": r.get("prerelease", False),
                                   "assets": r["assets"]}
                                  for tag, r in self.releases.items()]])
        elif args[:2] == ("gh", "api") and args[2].endswith("/commits/main"):
            output = self.HEAD_SHA + "\n"
        elif args[:3] == ("gh", "release", "view"):
            rel = self.releases.get(args[3])
            if rel is None:
                code = 1
            else:
                output = json.dumps({"isDraft": rel["draft"], "assets": rel["assets"]})
        elif args[:3] == ("gh", "release", "create"):
            tag = args[3]
            if "--generate-notes" in args and "--notes" in args:
                raise AssertionError(
                    "--generate-notes must never be combined with --notes")
            # publish_release.py passes ..., "--notes", <note>, *files: the
            # files start two positions after the flag (the note occupies one).
            notes_at = args.index("--notes")
            files = args[notes_at + 2:]
            self.releases[tag] = {"draft": True, "prerelease": False, "assets": []}
            for f in files:
                self._add_asset(tag, f)
        elif args[:3] == ("gh", "release", "upload"):
            rest = args[4:]
            files = tuple(rest[:-1]) if rest and rest[-1] == "--clobber" else tuple(rest)
            rel = self.releases.setdefault(args[3],
                                           {"draft": True, "prerelease": False, "assets": []})
            names = {Path(f).name for f in files}
            rel["assets"] = [a for a in rel["assets"] if a["name"] not in names]
            for f in files:
                self._add_asset(args[3], f)
        elif args[:3] == ("gh", "release", "edit") and "--draft=false" in args:
            self.releases[args[3]]["draft"] = False
        elif args[:3] == ("gh", "release", "delete"):
            removed = self.releases.pop(args[3], None)
            if removed is not None:
                # Keep tag inventory consistent with the released state so a
                # rerun sees the same tag set the real GitHub would report.
                self.tags.discard(args[3])
        elif args[:3] == ("git", "ls-remote", "--tags"):
            output = "".join(f"1234 refs/tags/{t}\n" for t in sorted(self.tags))
        if check and code != 0:
            raise subprocess.CalledProcessError(code, args)
        return SimpleNamespace(stdout=output, returncode=code)

def deletes_of(calls):
    """Asset DELETE invocations: gh api repos/.../releases/assets/<id> -X DELETE."""
    return [c for c in calls if c[:2] == ("gh", "api") and c[-2:] == ("-X", "DELETE")]


class DraftReleaseRecoveryTests(unittest.TestCase):
    def setUp(self):
        self.gh = FakeGitHub()

    def run_main(self, apk=APK_BYTES):
        cwd = os.getcwd()
        with tempfile.TemporaryDirectory() as directory:
            try:
                os.chdir(directory)
                source = Path("artifacts/android-apk/ThreadBloom.apk")
                source.parent.mkdir(parents=True)
                source.write_bytes(apk)
                env = {"GH_REPO": "test/repo", "GITHUB_SHA": FakeGitHub.HEAD_SHA,
                       "RELEASE_VERSION": "1.2.0", "SIGNING_MODE": "production"}
                with patch.dict(os.environ, env), patch.object(publish_release, "run", self.gh):
                    publish_release.main()
            finally:
                os.chdir(cwd)

    def test_empty_state_publishes_single_verified_apk(self):
        self.run_main()
        rel = self.gh.releases["v1.2.0"]
        self.assertFalse(rel["draft"])
        self.assertEqual([a["name"] for a in rel["assets"]], ["ThreadBloom.apk"])
        self.assertEqual(rel["assets"][0]["digest"], GOOD_DIGEST)

    def test_existing_draft_stray_assets_are_replaced(self):
        self.gh.releases["v1.2.0"] = {"draft": True, "assets": [
            {"id": 11, "name": "ThreadBloom.apk", "state": "uploaded", "digest": STALE_DIGEST},
            {"id": 12, "name": "stray.zip", "state": "uploaded", "digest": STALE_DIGEST}]}
        self.run_main()
        self.assertEqual(len(deletes_of(self.gh.calls)), 2)
        rel = self.gh.releases["v1.2.0"]
        self.assertFalse(rel["draft"])
        self.assertEqual([a["name"] for a in rel["assets"]], ["ThreadBloom.apk"])
        self.assertEqual(rel["assets"][0]["digest"], GOOD_DIGEST)

    def test_digest_mismatch_is_reported_after_one_repair_pass(self):
        self.gh.stale_upload = True
        with self.assertRaisesRegex(RuntimeError, "digest mismatch"):
            self.run_main()
        # The repair pass ran (assets deleted and re-uploaded), but verification refused.
        self.assertTrue(deletes_of(self.gh.calls))
        self.assertFalse(any(c[:3] == ("gh", "release", "delete") for c in self.gh.calls))
        self.assertFalse(any(c[:3] == ("gh", "release", "edit") for c in self.gh.calls))

    def test_digest_becomes_available_after_polls(self):
        gh = self.gh
        observations = {"count": 0}

        class MaturingProxy:
            """Delegate to FakeGitHub, hiding digests until the third snapshot."""

            def __call__(self, *args, check=True):
                result = gh(*args, check=check)
                if tuple(args)[:2] == ("gh", "api") and "--paginate" in args:
                    observations["count"] += 1
                    if observations["count"] > 2:
                        # GitHub finished computing the digest asynchronously.
                        for rel in gh.releases.values():
                            for asset in rel["assets"]:
                                if asset.get("digest") is None:
                                    asset["digest"] = GOOD_DIGEST
                return result

        self.gh = MaturingProxy()
        with patch.object(publish_release, "DIGEST_POLL_BACKOFF", (0,) * 6):
            self.run_main()  # must not raise: bounded retry absorbs the late digest
        # The digest only surfaces on the third paginate snapshot or later, so a
        # single-shot verification could not have passed.
        self.assertGreaterEqual(observations["count"], 3)
        rel = gh.releases["v1.2.0"]
        self.assertFalse(rel["draft"])
        self.assertEqual([a["name"] for a in rel["assets"]], ["ThreadBloom.apk"])
        self.assertEqual(rel["assets"][0]["digest"], GOOD_DIGEST)
        # A missing digest is "not ready yet", never a repair trigger: the single
        # publication is the initial 'gh release create ... *files' (empty start
        # takes the create branch in publish_release.py), and polling adds no
        # follow-up upload.
        creates = [c for c in gh.calls if c[:3] == ("gh", "release", "create")]
        self.assertEqual(len(creates), 1)
        self.assertTrue(any(a.endswith("ThreadBloom.apk") for a in creates[0]))
        self.assertEqual([c for c in gh.calls if c[:3] == ("gh", "release", "upload")], [])
        self.assertEqual(deletes_of(gh.calls), [])

    def test_digest_pending_exits_with_code_two_without_repair(self):
        gh = self.gh
        snapshots = {"count": 0}

        class NeverMaturingProxy:
            """Delegate to FakeGitHub while keeping every digest permanently None."""

            def __call__(self, *args, check=True):
                result = gh(*args, check=check)
                for rel in gh.releases.values():
                    for asset in rel["assets"]:
                        asset["digest"] = None
                if tuple(args)[:2] == ("gh", "api") and "--paginate" in args:
                    snapshots["count"] += 1
                return result

        self.gh = NeverMaturingProxy()
        budget = (0, 0)
        stdout = io.StringIO()
        with patch.object(publish_release, "DIGEST_POLL_BACKOFF", budget):
            with contextlib.redirect_stdout(stdout):
                with self.assertRaises(SystemExit) as ctx:
                    self.run_main()
        # A pending digest is a dedicated non-fatal outcome: exit code 2 with an
        # explicit message, and neither repair nor deletion ever runs.
        self.assertEqual(ctx.exception.code, 2)
        self.assertIn(
            "digest still pending after polling; release asset remains draft/incomplete",
            stdout.getvalue())
        # DigestUnavailable skips the repair pass entirely: main() runs verify()
        # exactly once, which takes one initial snapshot plus len(DIGEST_POLL_BACKOFF)
        # polls, and never re-uploads the asset.
        self.assertEqual(snapshots["count"], 1 + len(budget))
        self.assertEqual(deletes_of(gh.calls), [])
        creates = [c for c in gh.calls if c[:3] == ("gh", "release", "create")]
        self.assertEqual(len(creates), 1)
        self.assertEqual([c for c in gh.calls if c[:3] == ("gh", "release", "upload")], [])
        self.assertFalse(any(c[:3] == ("gh", "release", "edit") for c in gh.calls))
        self.assertTrue(gh.releases["v1.2.0"]["draft"])

    def test_asset_state_matures_on_second_retry_publishes_without_repair(self):
        # Start from an existing draft whose single asset is still uploading.
        self.gh.releases["v1.2.0"] = {"draft": True, "prerelease": False, "assets": [
            {"id": 41, "name": "ThreadBloom.apk", "state": "uploading", "digest": GOOD_DIGEST}]}
        gh = self.gh
        states = {"count": 0}

        class MaturingStateProxy:
            """Delegate to FakeGitHub; the asset turns 'uploaded' on the 2nd read."""

            def __call__(self, *args, check=True):
                result = gh(*args, check=check)
                if tuple(args)[:2] == ("gh", "api") and "--paginate" in args:
                    states["count"] += 1
                    if states["count"] >= 2:
                        for rel in gh.releases.values():
                            for asset in rel["assets"]:
                                if asset["name"] == "ThreadBloom.apk":
                                    asset["state"] = "uploaded"
                return result

        self.gh = MaturingStateProxy()
        with patch.object(publish_release, "ASSET_STATE_POLL_BACKOFF", (0, 0, 0, 0)):
            self.run_main()
        # The state only reads 'uploaded' from the second snapshot onward, so a
        # single-shot check would have triggered a destructive repair pass.
        self.assertGreaterEqual(states["count"], 2)
        rel = gh.releases["v1.2.0"]
        self.assertFalse(rel["draft"])
        self.assertEqual([a["name"] for a in rel["assets"]], ["ThreadBloom.apk"])
        self.assertEqual(rel["assets"][0]["state"], "uploaded")
        self.assertEqual(rel["assets"][0]["digest"], GOOD_DIGEST)
        # Successful publication without any repair: nothing deleted, nothing
        # re-uploaded, and no fresh create.
        self.assertEqual(deletes_of(gh.calls), [])
        self.assertEqual([c for c in gh.calls if c[:3] == ("gh", "release", "upload")], [])
        self.assertEqual([c for c in gh.calls if c[:3] == ("gh", "release", "create")], [])

    def test_rerun_is_idempotent(self):
        # Start from an existing empty draft so the first run takes the upload path.
        self.gh.releases["v1.2.0"] = {"draft": True, "assets": []}
        # Seed an old published release so the post-publication cleanup path runs.
        self.gh.releases["v1.1.0"] = {"draft": False, "assets": [
            {"id": 5, "name": "ThreadBloom-1.1.0.apk", "state": "uploaded", "digest": STALE_DIGEST}]}
        self.run_main()
        self.run_main()  # second run must succeed without touching the good release
        rel = self.gh.releases["v1.2.0"]
        self.assertEqual([a["name"] for a in rel["assets"]], ["ThreadBloom.apk"])
        releases_deleted = [c for c in self.gh.calls if c[:3] == ("gh", "release", "delete")]
        self.assertEqual(releases_deleted, [("gh", "release", "delete", "v1.1.0", "--yes")])
        uploads = [c for c in self.gh.calls if c[:3] == ("gh", "release", "upload")]
        self.assertEqual(len(uploads), 1)

    def test_published_release_with_bad_content_refuses_to_change(self):
        self.gh.releases["v1.2.0"] = {"draft": False, "assets": [
            {"id": 21, "name": "ThreadBloom.apk", "state": "uploaded", "digest": STALE_DIGEST}]}
        with self.assertRaisesRegex(RuntimeError, "already published"):
            self.run_main()
        self.assertEqual(deletes_of(self.gh.calls), [])

    def test_normalize_digest_matches_across_case_and_prefix(self):
        hex_lower = hashlib.sha256(APK_BYTES).hexdigest()
        hex_upper = hex_lower.upper()
        # Same hex digest, different case and algo prefix spelling: equivalent.
        self.assertEqual(
            publish_release.normalize_digest("SHA256:" + hex_upper),
            publish_release.normalize_digest("sha256:" + hex_lower))
        self.assertEqual(publish_release.normalize_digest(hex_upper),
                         publish_release.normalize_digest("sha256:" + hex_lower))
        # Different hex content stays distinct after normalization.
        self.assertNotEqual(publish_release.normalize_digest("sha256:deadbeef"),
                            publish_release.normalize_digest("sha256:cafebabe"))
        # Missing digest is preserved as None for the polling path.
        self.assertIsNone(publish_release.normalize_digest(None))

    def test_release_create_uses_notes_only(self):
        self.run_main()
        # Auto-generated notes must never be requested alongside our hand-written note.
        self.assertFalse(any("--generate-notes" in c for c in self.gh.calls))
        creates = [c for c in self.gh.calls if c[:3] == ("gh", "release", "create")]
        self.assertEqual(len(creates), 1)
        create = creates[0]
        self.assertIn("--notes", create)
        # ..., "--notes", <note>, *files: the note text follows the flag directly.
        note = create[create.index("--notes") + 1]
        self.assertIn("v1.2.0", note)
        self.assertIn("SHA-256:", note)

    def test_cleanup_keeps_draft_and_prerelease(self):
        # Seed the mock repo: one ordinary old release plus a draft and a
        # pre-release that cleanup must leave untouched.
        self.gh.releases["v1.1.0"] = {"draft": False, "prerelease": False, "assets": [
            {"id": 31, "name": "ThreadBloom-1.1.0.apk", "state": "uploaded",
             "digest": STALE_DIGEST}]}
        self.gh.releases["v0.0.1"] = {"draft": True, "prerelease": False, "assets": [
            {"id": 32, "name": "wip.apk", "state": "uploaded", "digest": STALE_DIGEST}]}
        self.gh.releases["v0.0.2"] = {"draft": False, "prerelease": True, "assets": [
            {"id": 33, "name": "beta.apk", "state": "uploaded", "digest": STALE_DIGEST}]}
        self.run_main()
        self.assertIn("v0.0.1", self.gh.releases)
        self.assertIn("v0.0.2", self.gh.releases)
        self.assertNotIn("v1.1.0", self.gh.releases)
        releases_deleted = [c for c in self.gh.calls if c[:3] == ("gh", "release", "delete")]
        self.assertEqual(releases_deleted, [("gh", "release", "delete", "v1.1.0", "--yes")])


if __name__ == "__main__":
    unittest.main()