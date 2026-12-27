"""Publish verified Android artifacts, then retain only the newest stable release."""
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path

from release_version import parse_tag


def run(*args, check=True):
    return subprocess.run(args, text=True, capture_output=True, check=check)


def gh_json(*args):
    return json.loads(run("gh", *args).stdout)


def older_tags(tags, current):
    version = parse_tag(current)
    if version is None:
        raise ValueError("Invalid release tag")
    return sorted({tag for tag in tags if parse_tag(tag) is not None and parse_tag(tag) < version})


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
    note = "Signed with the configured release key."
    digest = "sha256:" + hashlib.sha256(apk.read_bytes()).hexdigest()
    existing = run("gh", "release", "view", tag, "--json", "isDraft", check=False)
    if existing.returncode == 0:
        if json.loads(existing.stdout)["isDraft"]:
            run("gh", "release", "upload", tag, *files, "--clobber")
    else:
        run("gh", "release", "create", tag, "--target", sha, "--draft", "--title",
            f"ThreadBloom {tag}", "--notes", note, "--generate-notes", *files)

    def verify():
        pages = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
        matches = [item for page in pages for item in page if item["tag_name"] == tag]
        if len(matches) != 1:
            raise RuntimeError("Release not found or ambiguous")
        data = matches[0]
        uploaded = {a["name"] for a in data["assets"] if a["state"] == "uploaded"}
        if uploaded != {name} or len(data["assets"]) != 1:
            raise RuntimeError("Release must contain exactly one verified APK")
        if data["assets"][0].get("digest") != digest:
            raise RuntimeError("Uploaded APK digest mismatch")
        return data

    data = verify()
    if data["draft"]:
        run("gh", "release", "edit", tag, "--draft=false", "--latest")
    if verify()["draft"]:
        raise RuntimeError("Release is still a draft")

    if run("gh", "api", f"repos/{repo}/commits/main", "--jq", ".sha").stdout.strip() != sha:
        return
    # Only clean up after the new release is public and its APKs are present.
    pages = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
    releases = [item["tag_name"] for page in pages for item in page]
    for old in older_tags(releases, tag):
        run("gh", "release", "delete", old, "--yes")
    refs = run("git", "ls-remote", "--tags", "--refs", "origin").stdout.splitlines()
    tags = [line.split("refs/tags/", 1)[1] for line in refs if "refs/tags/" in line]
    for old in older_tags(tags, tag):
        run("git", "push", "origin", f":refs/tags/{old}")
    print(f"Published {tag} and removed older stable releases and tags")


if __name__ == "__main__":
    main()
