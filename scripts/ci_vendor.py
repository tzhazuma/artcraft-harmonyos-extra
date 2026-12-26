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


def normalize_subtable_manifests(root: Path, include_vendor: bool = True):
    """crates.io-normalized manifests (e.g. vendored hayro-* crates) spell dependencies as
    [dependencies.foo] sub-tables; vendor_crates.py's line rewriter only handles inline entries.
    Fold sub-tables into inline entries under their parent [dependencies] section and drop
    dev-dependency / lints tables."""
    import re
    changed = 0
    manifests = list(root.glob("crates/**/Cargo.toml"))
    if include_vendor:
        manifests = list(root.glob("vendor/**/Cargo.toml")) + manifests
    for manifest in manifests:
        text = manifest.read_text()
        if not re.search(r"^\[(dependencies|build-dependencies|dev-dependencies|lints)[.\]]", text, re.M):
            continue
        lines = text.splitlines()
        out = []
        pending = {}  # parent section -> list of inline entries
        skip = False
        current_sub = None
        sub_kv = []
        section_re = re.compile(r"^\[([^\]]+)\]\s*(#.*)?$")

        def flush_sub():
            nonlocal current_sub, sub_kv
            if current_sub is not None:
                name, parent = current_sub
                if parent is not None and sub_kv:
                    entry = f"{name} = {{ " + ", ".join(sub_kv) + " }"
                    pending.setdefault(parent, []).append(entry)
                current_sub = None
                sub_kv = []

        for line in lines:
            m = section_re.match(line)
            if m:
                flush_sub()
                sec = m.group(1).strip()
                if re.match(r"^(target\..+\.)?(dev-dependencies|lints)(\.|$)", sec) or sec.startswith("lints."):
                    skip = True
                    continue
                if sec.startswith("dev-dependencies.") or sec.startswith("lints.") or ".dev-dependencies." in sec or ".lints." in sec:
                    skip = True
                    continue
                dm = re.match(r"^(target\..+\.)?(dependencies|build-dependencies)\.([A-Za-z0-9_-]+)$", sec)
                if dm:
                    parent = (dm.group(1) or "") + dm.group(2)
                    current_sub = (dm.group(3), parent)
                    skip = True
                    continue
                skip = False
                out.append(line)
                if sec in pending:
                    out.extend(pending.pop(sec))
                continue
            if skip:
                if current_sub is not None and line.strip() and not line.strip().startswith("#"):
                    sub_kv.append(line.strip())
                continue
            out.append(line)
        flush_sub()
        for sec, entries in pending.items():
            out.append("")
            out.append(f"[{sec}]")
            out.extend(entries)
        new = chr(10).join(out) + chr(10)
        try:
            import tomllib
            tomllib.loads(new)
        except Exception as e:  # noqa: BLE001
            print(f"warning: skipping sub-table normalization for {manifest}: {e}")
            continue
        manifest.write_text(new)
        changed += 1
    if changed:
        print(f"normalized dependency sub-tables in {changed} manifest(s) under {root}")


def drop_target_dep(manifest: Path, section_header: str, dep: str):
    """Remove one crates.io dependency from a [target.'cfg(...)'.dependencies] table; drop the
    table if it becomes empty. Used for deps upstream gates on target_os = "linux" that do not
    apply to OHOS (whose Rust target reports target_os = "linux" + target_env = "ohos")."""
    import re
    text = manifest.read_text()
    lines = text.splitlines()
    out, i, changed = [], 0, 0
    while i < len(lines):
        line = lines[i]
        if line.strip() == section_header:
            j = i + 1
            body = []
            while j < len(lines) and not re.match(r"^\s*\[", lines[j]):
                body.append(lines[j])
                j += 1
            kept = []
            for b in body:
                if re.match(rf"^\s*{re.escape(dep)}\s*=", b):
                    changed += 1
                    continue
                kept.append(b)
            if any(x.strip() and not x.strip().startswith("#") for x in kept):
                out.append(line)
                out.extend(kept)
            i = j
            continue
        out.append(line)
        i += 1
    if changed:
        manifest.write_text("\n".join(out) + "\n")
    return changed


def patch_vendor_for_ohos(out: Path, patch: str):
    """OHOS-specific fixes to the vendored craft-anything AI closure (deterministic, asserted)."""
    if patch != "ohos-ai":
        raise SystemExit(f"unknown vendor_patch {patch!r}")
    # 1) aarch64-unknown-linux-ohos has target_os="linux" + target_env="ohos", so upstream's
    #    cfg(target_os="linux") keyring (D-Bus secret service) and x11rb deps would be pulled in.
    #    Drop them; keys.rs falls back to the owner-only file store (same as Android/macOS-free).
    ai_manifest = out / "ai" / "Cargo.toml"
    n_key = drop_target_dep(ai_manifest, "[target.'cfg(target_os = \"linux\")'.dependencies]", "keyring")
    if n_key != 1:
        raise SystemExit(f"ohos-ai patch: expected 1 keyring target dep in ai/Cargo.toml, got {n_key}")
    keys_rs = out / "ai" / "src" / "keys.rs"
    text = keys_rs.read_text()
    old = 'any(target_os = "linux", target_os = "macos", windows)'
    if text.count(old) != 2:
        raise SystemExit(f"ohos-ai patch: expected 2 keychain cfg gates in keys.rs, got {text.count(old)}")
    keys_rs.write_text(text.replace(old, 'any(target_os = "macos", windows)'))
    plat_manifest = out / "platform" / "Cargo.toml"
    n_x11 = drop_target_dep(plat_manifest, "[target.'cfg(target_os = \"linux\")'.dependencies]", "x11rb")
    if n_x11 != 1:
        raise SystemExit(f"ohos-ai patch: expected 1 x11rb target dep in platform/Cargo.toml, got {n_x11}")
    print("ohos-ai vendor patch: removed linux keyring + x11rb target deps; keychain module excluded on linux/OHOS (file + env key fallback)")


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
    pinned = (cfg.get("sha") or "").strip()
    if pinned:
        if len(pinned) != 40 or any(c not in "0123456789abcdef" for c in pinned):
            raise SystemExit(f"bad pinned sha for {a.app}: {pinned!r}")
        if cfg.get("commit") and cfg["commit"] != pinned:
            raise SystemExit(f"pinned sha {pinned} != commit {cfg['commit']} for {a.app}")
        url = f"https://codeload.github.com/{cfg['owner']}/{cfg['repo']}/tar.gz/{pinned}"
    else:
        url = f"https://codeload.github.com/{cfg['owner']}/{cfg['repo']}/tar.gz/refs/tags/{cfg['tag']}"
    print(f"fetching {url}")
    fetch(url, tar)
    print(f"downloaded {tar.stat().st_size} bytes")
    src = extract_tar(tar, work / "src")
    print(f"upstream source: {src}")
    if pinned:
        ok_names = {f"{cfg['repo']}-{pinned}", f"{cfg['repo']}-{pinned[:12]}", f"{cfg['repo']}-{pinned[:7]}"}
        if src.name not in ok_names:
            raise SystemExit(f"pinned source mismatch: extracted {src.name}, expected one of {sorted(ok_names)}")
        if not (src / "Cargo.toml").exists():
            raise SystemExit(f"extracted source has no Cargo.toml: {src}")
        print(f"pinned commit verified: {pinned} (top dir {src.name})")
    normalize_subtable_manifests(src, include_vendor=False)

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
        normalize_subtable_manifests(dest)
        cmd += ["--extra-workspace", f"{ex['url']}@{ex['rev']}={dest}"]
    print("running:", " ".join(cmd))
    subprocess.run(cmd, check=True)
    patch = (cfg.get("vendor_patch") or "").strip()
    if patch:
        patch_vendor_for_ohos(Path(a.out), patch)
    print("vendor done:", sorted(p.name for p in Path(a.out).iterdir()))


if __name__ == "__main__":
    main()
