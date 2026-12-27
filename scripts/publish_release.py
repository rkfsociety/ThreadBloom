"""Publish verified Android artifacts, then retain only the newest stable release."""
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
    debug = list(Path("artifacts/android-debug").glob("*.apk"))
    release = list(Path("artifacts/android-release").glob("*.apk"))
    if len(debug) != 1 or len(release) != 1:
        raise ValueError("Expected exactly one debug and one release APK")
    debug_name = "ThreadBloom-Android-debug.apk"
    release_name = ("ThreadBloom-Android-unsigned.apk" if "unsigned" in release[0].name
                    else "ThreadBloom-Android-release.apk")
    shutil.copyfile(debug[0], output / debug_name)
    shutil.copyfile(release[0], output / release_name)
    files = [str(output / debug_name), str(output / release_name)]
    existing = run("gh", "release", "view", tag, "--json", "isDraft", check=False)
    if existing.returncode == 0:
        if json.loads(existing.stdout)["isDraft"]:
            run("gh", "release", "upload", tag, *files, "--clobber")
    else:
        run("gh", "release", "create", tag, "--target", sha, "--draft", "--title",
            f"ThreadBloom {tag}", "--generate-notes", *files)

    def verify():
        pages = gh_json("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100")
        matches = [item for page in pages for item in page if item["tag_name"] == tag]
        if len(matches) != 1:
            raise RuntimeError("Release not found or ambiguous")
        data = matches[0]
        uploaded = {a["name"] for a in data["assets"] if a["state"] == "uploaded"}
        if not {debug_name, release_name} <= uploaded:
            raise RuntimeError("Release assets are incomplete")
        return data

    data = verify()
    if data["draft"]:
        run("gh", "release", "edit", tag, "--draft=false", "--latest")
    if verify()["draft"]:
        raise RuntimeError("Release is still a draft")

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
