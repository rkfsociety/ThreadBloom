"""Compute the next stable release from Git tags and conventional commits."""
import json
import os
import re
import subprocess
import tomllib
from pathlib import Path

TAG = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")


def parse_tag(tag):
    match = TAG.fullmatch(tag)
    return tuple(map(int, match.groups())) if match else None


def choose_version(base, latest, messages, bump="auto"):
    if latest is None:
        return base
    major, minor, patch = latest
    if bump == "auto":
        if any("BREAKING CHANGE:" in m or re.match(r"\w+(\([^)]*\))?!:", m) for m in messages):
            bump = "major"
        elif any(re.match(r"feat(\([^)]*\))?:", m) for m in messages):
            bump = "minor"
        else:
            bump = "patch"
    if bump == "major":
        return major + 1, 0, 0
    if bump == "minor":
        return major, minor + 1, 0
    if bump == "patch":
        return major, minor, patch + 1
    raise ValueError(f"Unknown bump: {bump}")


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def main():
    base = tuple(map(int, tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"].split(".")))
    tags = [(parse_tag(tag), tag) for tag in git("tag", "--list", "v*").splitlines()]
    tags = [(version, tag) for version, tag in tags if version is not None]
    latest, tag = max(tags) if tags else (None, None)
    head = git("rev-parse", "HEAD")
    same = tag is not None and git("rev-parse", f"{tag}^{{commit}}") == head
    if same:
        version = latest
    else:
        revision = f"{tag}..HEAD" if tag else "HEAD"
        messages = git("log", "--format=%B%x00", revision).split("\0")
        version = choose_version(base, latest, [m.strip() for m in messages], os.getenv("RELEASE_BUMP", "auto"))
    name = ".".join(map(str, version))
    code = 1000 + int(os.getenv("GITHUB_RUN_NUMBER", "1"))
    if not 1 <= code <= 2100000000:
        raise ValueError("Android versionCode is out of range")
    values = {"version": name, "code": str(code)}
    if os.getenv("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a") as out:
            for key, value in values.items():
                print(f"{key}={value}", file=out)
    print(json.dumps(values))


if __name__ == "__main__":
    main()
