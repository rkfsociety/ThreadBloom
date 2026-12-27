"""Publish a verified Android artifact, then prune older version releases."""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from release_version import parse_tag

# GitHub computes release-asset digests asynchronously right after upload, so a
# fresh asset can legitimately report digest=None. Retry a missing digest on
# this backoff schedule (~2.8 minutes total) instead of failing instantly;
# tests may patch the schedule (zero waits disable the pause entirely).
DIGEST_POLL_BACKOFF = (3, 3, 5, 5, 10, 10, 15, 15, 20, 20, 30, 30)

# A freshly uploaded asset may briefly report state != 'uploaded'. Re-read the
# release state on this schedule (up to 5 reads total) before reporting
# a non-uploaded asset as a failure;
# tests may patch the schedule (zero waits disable the pause entirely).
ASSET_STATE_POLL_BACKOFF = (3, 3, 3, 3)


class DigestUnavailable(RuntimeError):
    """The remote digest never appeared within the backoff budget."""


def normalize_digest(value):
    """Drop an optional 'algo:' prefix and lowercase the hex for comparison."""
    if value is None:
        return None
    text = str(value)
    if ":" in text:
        text = text.split(":", 1)[1]
    return text.lower()


def run(*args, check=True):
    return subprocess.run(args, text=True, capture_output=True, check=check)


def gh_json(*args):
    return json.loads(run("gh", *args).stdout)


def main():
    repo = os.environ["GH_REPO"]
    sha = os.environ["GITHUB_SHA"]
    tag = "v" + os.environ["RELEASE_VERSION"]
    if parse_tag(tag) is None:
        raise ValueError("Invalid version")
    head = run("gh", "api", f"repos/{repo}/commits/main", "--jq", ".sha").stdout.strip()
    if head != sha:
        print("Skipping superseded main commit")
        return

    output = Path("release-assets")
    output.mkdir(exist_ok=True)
    apk = Path("artifacts/android-apk/ThreadBloom.apk")
    if not apk.is_file() or apk.stat().st_size == 0:
        raise ValueError("Expected a signed Android APK")
    name = "ThreadBloom.apk"
    shutil.copyfile(apk, output / name)
    files = [str(output / name)]
    mode = os.environ.get("SIGNING_MODE")
    if mode != "production":
        raise ValueError("Unknown signing mode")
    digest = "sha256:" + hashlib.sha256(apk.read_bytes()).hexdigest()
    note = (f"ThreadBloom {tag}: signed production Android APK ({name}).\n"
            f"SHA-256: {digest}")

    def ensure_assets():
        """Upload to an empty draft, or verify its existing single APK."""
        existing = run("gh", "release", "view", tag, "--json", "isDraft,assets", check=False)
        if existing.returncode != 0:
            run("gh", "release", "create", tag, "--target", sha, "--draft", "--title",
                f"ThreadBloom {tag}", "--notes", note, *files)
            return
        info = json.loads(existing.stdout)
        assets = info.get("assets", [])
        sole = len(assets) == 1 and assets[0]["name"] == name
        remote = assets[0].get("digest") if sole else None
        if sole and (normalize_digest(remote) == normalize_digest(digest) or remote is None):
            # A previous run already left exactly the verified APK; stay idempotent.
            # A missing digest means GitHub is still computing it; verify() polls
            # that to completion instead of treating it as a repair trigger.
            return
        if assets or not info["isDraft"]:
            raise RuntimeError(
                f"Release {tag} already contains different assets; refusing to replace them")
        run("gh", "release", "upload", tag, *files)

    def verify():
        def snapshot():
            pages = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
            matches = [item for page in pages for item in page if item["tag_name"] == tag]
            if len(matches) != 1:
                raise RuntimeError(f"Expected exactly one release {tag}, found {len(matches)}")
            return matches[0]

        def state_ready(info):
            uploaded = {a["name"] for a in info["assets"] if a["state"] == "uploaded"}
            return uploaded == {name} and len(info["assets"]) == 1

        data = snapshot()
        # GitHub may briefly report a fresh upload as not-yet uploaded.
        found = ""
        for attempt in range(len(ASSET_STATE_POLL_BACKOFF) + 1):
            if state_ready(data):
                break
            found = ", ".join(sorted(a["name"] for a in data["assets"])) or "nothing"
            if attempt < len(ASSET_STATE_POLL_BACKOFF):
                wait = ASSET_STATE_POLL_BACKOFF[attempt]
                if wait > 0:
                    time.sleep(wait)
                data = snapshot()
        if not state_ready(data):
            raise RuntimeError(
                f"Release {tag} must contain exactly one verified APK; found: {found}")

        local = digest
        remote = data["assets"][0].get("digest")
        for wait in DIGEST_POLL_BACKOFF:
            if remote is not None:
                break
            # Async digest computation: bounded retry, not an instant refusal.
            if wait > 0:
                time.sleep(wait)
            data = snapshot()
            remote = data["assets"][0].get("digest")
        if remote is None:
            print(f"Digest unavailable for {tag}: local {local!r}, remote {remote!r}")
            raise DigestUnavailable(
                f"Uploaded APK digest unavailable for {tag} after {len(DIGEST_POLL_BACKOFF)} polls")
        if normalize_digest(remote) != normalize_digest(local):
            print(f"Digest mismatch for {tag}: local {local!r}, remote {remote!r}")
            raise RuntimeError(
                f"Uploaded APK digest mismatch for {tag}: local {local}, remote {remote}")
        return data

    ensure_assets()
    try:
        data = verify()
    except DigestUnavailable:
        print("digest still pending after polling; release asset remains draft/incomplete")
        sys.exit(2)

    if data["draft"]:
        run("gh", "release", "edit", tag, "--draft=false", "--latest")
    if verify()["draft"]:
        raise RuntimeError("Release is still a draft")

    # Never prune on a failed upload or superseded build. Only old version
    # releases/tags are eligible, never unrelated tags or future drafts.
    if run("gh", "api", f"repos/{repo}/commits/main", "--jq", ".sha").stdout.strip() != sha:
        print("Skipping cleanup for superseded main commit")
        return
    version = parse_tag(tag)
    releases = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
    for item in (item for page in releases for item in page):
        old = item["tag_name"]
        old_version = parse_tag(old)
        if old_version is not None and old_version < version:
            run("gh", "release", "delete", old, "--yes", "--cleanup-tag")
    tags = run("git", "ls-remote", "--tags", "origin").stdout.splitlines()
    for line in tags:
        ref = line.split()[-1]
        if ref.endswith("^{}"):
            continue
        old = ref.removeprefix("refs/tags/")
        old_version = parse_tag(old)
        if old_version is not None and old_version < version:
            # Release deletion may already have removed the tag.
            run("git", "push", "origin", "--delete", old)
    print(f"Published {tag}; pruned older version releases and tags")


if __name__ == "__main__":
    main()
