#!/usr/bin/env python3
"""CI-side vendoring: download the upstream source tarball on the runner, optionally check out
extra git workspaces (craft-libs), and run the local vendor_crates.py rewriter.

Runs only on GitHub Actions (fast network); local WSL never downloads upstream tarballs.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent


def fetch(url: str, dest: Path, tries: int = 4):
    last = None
    for i in range(tries):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "ac3b-ci-vendor"})
            with urllib.request.urlopen(req, timeout=120) as r, open(dest, "wb") as f:
                shutil.copyfileobj(r, f)
            return
        except Exception as e:  # noqa: BLE001
            last = e
            time.sleep(2 + 2 * i)
    raise SystemExit(f"download failed: {url}: {last}")


def extract_tar(tar_path: Path, dest: Path):
    dest.mkdir(parents=True, exist_ok=True)
    with tarfile.open(tar_path, "r:*") as tf:
        members = tf.getmembers()
        root = members[0].name.split("/")[0]
        tf.extractall(dest, filter="tar")
    return dest / root


def git_checkout(url: str, rev: str, dest: Path):
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0")
    run = lambda *a: subprocess.run(a, cwd=dest, check=True, env=env)
    run("git", "init", "-q")
    run("git", "remote", "add", "origin", url)
    run("git", "fetch", "-q", "--depth", "1", "origin", rev)
    run("git", "checkout", "-q", "FETCH_HEAD")
    return dest


def fix_extra_manifests(root: Path):
    """vendor_crates.py resolves non-workspace path deps relative to the workspace root; rewrite
    crate-relative `../../vendor/<crate>` paths in an extra workspace checkout to `vendor/<crate>`."""
    n = 0
    for manifest in root.glob("crates/**/Cargo.toml"):
        text = manifest.read_text()
        new = text.replace('"../../vendor/', '"vendor/').replace('"../vendor/', '"vendor/')
        if new != text:
            manifest.write_text(new)
            n += 1
    if n:
        print(f"rewrote {n} manifest(s) in {root} to workspace-root vendor paths")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", required=True)
    ap.add_argument("--apps-json", default=str(HERE.parent / "apps.json"))
    ap.add_argument("--work", required=True, help="scratch directory (runner temp)")
    ap.add_argument("--out", required=True, help="vendor output directory (rust/<app>/vendor)")
    a = ap.parse_args()

    cfg = json.loads(Path(a.apps_json).read_text())[a.app]
    work = Path(a.work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    tar = work / f"{cfg['repo']}.tar.gz"
    url = f"https://codeload.github.com/{cfg['owner']}/{cfg['repo']}/tar.gz/refs/tags/{cfg['tag']}"
    print(f"fetching {url}")
    fetch(url, tar)
    print(f"downloaded {tar.stat().st_size} bytes")
    src = extract_tar(tar, work / "src")
    print(f"upstream source: {src}")

    cmd = [
        sys.executable,
        str(HERE / "vendor_crates.py"),
        "--upstream", str(src),
        "--crates", cfg["crates"],
        "--out", a.out,
    ]
    for i, ex in enumerate(cfg.get("extra") or []):
        dest = work / f"extra-{i}"
        print(f"checkout extra workspace {ex['url']} @ {ex['rev']}")
        git_checkout(ex["url"], ex["rev"], dest)
        fix_extra_manifests(dest)
        cmd += ["--extra-workspace", f"{ex['url']}@{ex['rev']}={dest}"]
    print("running:", " ".join(cmd))
    subprocess.run(cmd, check=True)
    print("vendor done:", sorted(p.name for p in Path(a.out).iterdir()))


if __name__ == "__main__":
    main()
