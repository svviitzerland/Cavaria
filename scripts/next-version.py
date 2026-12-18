#!/usr/bin/env python3
"""Works out the next release version from the git tags and Cargo.toml.

    python3 scripts/next-version.py alpha|beta|stable [patch|minor|major]

Prints the version without the leading "v", for example 0.1.0-alpha.3.

- A version that has alphas or betas but no stable tag yet is "in progress". New alphas, betas and
  the stable release go to that version, and the bump is ignored.
- With nothing in progress, the next version is the last stable tag bumped by `bump`. Before the
  first stable tag it is the version in Cargo.toml.
- Cargo.toml is a floor: raise it by hand to jump to a version.
- Alphas stop once a beta of the same version exists, so the order stays alpha, beta, stable.
"""
import os
import re
import subprocess
import sys

TAG = re.compile(r"^v(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta)\.(\d+))?$")


def fail(msg):
    print(f"error: {msg}", file=sys.stderr)
    sys.exit(1)


def cargo_version(root):
    with open(os.path.join(root, "Cargo.toml")) as f:
        m = re.search(r'^version\s*=\s*"(\d+)\.(\d+)\.(\d+)', f.read(), re.M)
    if not m:
        fail("no version in Cargo.toml")
    return tuple(int(x) for x in m.groups())


def tags(root):
    out = subprocess.run(["git", "tag", "--list", "v*"], cwd=root, capture_output=True, text=True, check=True).stdout
    found = []
    for line in out.split():
        m = TAG.match(line.strip())
        if m:
            core = tuple(int(x) for x in m.group(1, 2, 3))
            found.append((core, m.group(4), int(m.group(5) or 0)))
    return found


def bumped(v, bump):
    major, minor, patch = v
    if bump == "major":
        return (major + 1, 0, 0)
    if bump == "minor":
        return (major, minor + 1, 0)
    return (major, minor, patch + 1)


def next_version(channel, bump, all_tags, floor):
    stable = max((c for c, ch, _ in all_tags if ch is None), default=None)
    pending = max((c for c, ch, _ in all_tags if ch and (stable is None or c > stable)), default=None)
    if pending:
        target = pending
    elif stable:
        target = bumped(stable, bump)
    else:
        target = floor
    target = max(target, floor)
    core = ".".join(map(str, target))
    if channel == "stable":
        return core
    if channel == "alpha" and any(c == target and ch == "beta" for c, ch, _ in all_tags):
        fail(f"{core} is already in beta. Release a beta or stable, or raise the version in Cargo.toml.")
    n = max((n for c, ch, n in all_tags if c == target and ch == channel), default=0) + 1
    return f"{core}-{channel}.{n}"


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("alpha", "beta", "stable"):
        fail("usage: next-version.py alpha|beta|stable [patch|minor|major]")
    bump = sys.argv[2] if len(sys.argv) > 2 else "patch"
    if bump not in ("patch", "minor", "major"):
        fail(f"unknown bump {bump!r}")
    root = os.environ.get("REPO_ROOT", os.getcwd())
    print(next_version(sys.argv[1], bump, tags(root), cargo_version(root)))


if __name__ == "__main__":
    main()
