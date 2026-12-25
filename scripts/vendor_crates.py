#!/usr/bin/env python3
"""Vendor selected crates from an upstream Rust workspace checkout into a standalone
directory layout usable by an offline bridge crate.

For every selected crate (plus the transitive closure of its intra-workspace path
dependencies) this copies the crate directory and rewrites its Cargo.toml so that
`workspace = true` inheritance becomes concrete values:

  * [package] keys (version, edition, license, rust-version, repository) -> values
  * intra-workspace path dependencies -> relative `path = "../<dir>"` entries
  * crates.io workspace dependencies -> their version/features
  * git dependencies that point at an extra workspace given with
    `--extra-workspace url@rev=checkout` -> copied from that checkout and rewritten to
    `path = "../craft-<dir>"` (used for the craft-libs crates the ArtCraft apps depend on)
  * optional path dependencies whose target is not vendored (e.g. excluded `vendor/`
    directories) are dropped together with their `dep:` feature entries
  * [lints], [dev-dependencies] and target dev-dependencies -> dropped
"""
import argparse
import re
import shutil
import sys
import tomllib
from pathlib import Path

HEADER_RE = re.compile(r"^\s*\[([^\]]+)\]\s*(#.*)?$")
KEY_PATH_RE = re.compile(r"^([A-Za-z0-9_-]+)\.([A-Za-z0-9_-]+)\s*=\s*(.+?)\s*$")
DEP_SECTION_RE = re.compile(r"^(build-dependencies|dependencies|target\..+\.(?:build-dependencies|dependencies))$")


def toml_scalar(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, str):
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(v, list):
        return "[" + ", ".join(toml_scalar(x) for x in v) + "]"
    raise TypeError(f"unsupported TOML value {v!r}")


def inline_table(d):
    return "{ " + ", ".join(f"{k} = {toml_scalar(v)}" for k, v in d.items()) + " }"


def parse_value(rhs):
    return tomllib.loads("v = " + rhs)["v"]


def read_toml(path):
    with open(path, "rb") as f:
        return tomllib.load(f)


def norm_git(url):
    u = url.strip().rstrip("/")
    if u.endswith(".git"):
        u = u[:-4]
    return u.lower()


class Workspace:
    def __init__(self, name, root, prefix=""):
        self.name = name
        self.root = Path(root).resolve()
        self.prefix = prefix
        ws = read_toml(self.root / "Cargo.toml")
        w = ws.get("workspace", {})
        self.pkg = w.get("package", {})
        self.deps = w.get("dependencies", {})
        # package name -> source dir name (relative to root) for every path dep in [workspace.dependencies]
        self.pkg_to_rel = {}
        for key, spec in self.deps.items():
            if isinstance(spec, dict) and "path" in spec:
                pkg = spec.get("package", key)
                self.pkg_to_rel[pkg] = Path(spec["path"]).as_posix()
        # also index crates/ dirs by package name (for git deps that are not in workspace.dependencies)
        crates_dir = self.root / "crates"
        if crates_dir.is_dir():
            for c in crates_dir.iterdir():
                if (c / "Cargo.toml").exists():
                    try:
                        m = read_toml(c / "Cargo.toml")
                    except Exception:
                        continue
                    pkg = m.get("package", {}).get("name")
                    if pkg and pkg not in self.pkg_to_rel:
                        self.pkg_to_rel[pkg] = "crates/" + c.name
        self.out_name = {}
        for pkg, rel in self.pkg_to_rel.items():
            self.out_name[pkg] = prefix + Path(rel).name

    def src_dir(self, rel):
        return (self.root / rel).resolve()


class Vendorer:
    def __init__(self, up_ws, extra_ws):
        self.workspaces = [up_ws] + extra_ws
        self.selected = {}  # (ws.name, rel) -> (ws, rel, out_dirname, pkgname)
        self.order = []

    def find_extra(self, base):
        url = norm_git(base.get("git", ""))
        rev = base.get("rev")
        for ws in self.workspaces[1:]:
            if norm_git(ws.url) == url and (rev is None or ws.rev == rev or rev.startswith(ws.rev) or ws.rev.startswith(rev)):
                return ws
        raise SystemExit(f"no --extra-workspace checkout for git dependency {base.get('git')} rev={rev}")

    def resolve(self, ws, key, spec, ctx):
        """Resolve one dependency entry (after workspace inheritance) to a vendored dir or None (crates.io).

        Returns (out, dropped) where out is the rewritten dep table (without path key) or None.
        """
        if "workspace" in spec:
            if spec["workspace"] is not True:
                raise SystemExit(f"{ctx}: unsupported workspace dep spec {spec!r}")
            if key not in ws.deps:
                raise SystemExit(f"{ctx}: dependency {key!r} is workspace=true but missing from [workspace.dependencies]")
            base = ws.deps[key]
            if not isinstance(base, dict):
                base = {"version": base}
            base = dict(base)
            extra = {k: v for k, v in spec.items() if k != "workspace"}
            if "features" in base and "features" in extra:
                merged = list(base["features"])
                for f in extra["features"]:
                    if f not in merged:
                        merged.append(f)
                extra = dict(extra)
                extra["features"] = merged
            base.update({k: v for k, v in extra.items() if k != "features"})
            if "features" in extra and "features" not in base:
                base["features"] = extra["features"]
        else:
            base = dict(spec) if isinstance(spec, dict) else {"version": spec}
        base = dict(base)
        optional = bool(base.get("optional", False))

        if "path" in base:
            rel = (Path(ws.root) / base["path"]).resolve()
            try:
                rel.relative_to(ws.root)
            except ValueError:
                rel = None
            if rel is not None and (rel / "Cargo.toml").exists():
                inner = rel.relative_to(ws.root).as_posix()
                # internal crate: vendored in place (find its package name)
                pkg = base.get("package", key)
                outdir = ws.prefix + Path(inner).name
                self.queue(ws, inner, outdir, pkg)
                return rewrite_to_path(base, outdir)
            # path outside the workspace root (excluded vendor dir) or missing
            if optional:
                return "__DROP__"
            raise SystemExit(f"{ctx}: non-optional path dependency {key!r} ({base['path']}) cannot be vendored")

        if "git" in base:
            if optional:
                # optional git dependency whose feature is not enabled by this port: leave it out
                return "__DROP__"
            other = self.find_extra(base)
            pkg = base.get("package", key)
            if pkg not in other.pkg_to_rel:
                raise SystemExit(f"{ctx}: git dependency {key!r} ({pkg}) not found in extra workspace {other.name}")
            inner = other.pkg_to_rel[pkg]
            outdir = other.out_name[pkg]
            self.queue(other, inner, outdir, pkg)
            return rewrite_to_path(base, outdir)

        return base  # crates.io dependency

    def queue(self, ws, rel, outdir, pkg):
        k = (ws.name, rel)
        if k in self.selected:
            return
        self.selected[k] = (ws, rel, outdir, pkg)
        self.order.append(k)

    def collect(self, ws, rel, outdir, pkg):
        ctx = f"{pkg} ({outdir})"
        manifest_path = ws.src_dir(rel) / "Cargo.toml"
        m = read_toml(manifest_path)
        dropped = set()
        for section in ("dependencies", "build-dependencies"):
            for key, spec in (m.get(section) or {}).items():
                res = self.resolve(ws, key, spec, ctx)
                if res == "__DROP__":
                    dropped.add(key)
        for tname, t in (m.get("target") or {}).items():
            for section in ("dependencies", "build-dependencies"):
                for key, spec in (t.get(section) or {}).items():
                    res = self.resolve(ws, key, spec, ctx)
                    if res == "__DROP__":
                        dropped.add(key)
        return dropped

    def rewrite_manifest(self, ws, rel, outdir, pkg, dropped):
        src = ws.src_dir(rel) / "Cargo.toml"
        src_text = src.read_text()
        out = []
        section = None
        drop_rest = False
        for raw in src_text.splitlines():
            line = raw
            h = HEADER_RE.match(line)
            if h:
                section = h.group(1).strip()
                if section.startswith("dependencies.") or section.startswith("build-dependencies.") or re.match(
                    r"^target\..+\.(build-)?dependencies\.", section
                ):
                    raise SystemExit(f"{pkg}: dependency sub-tables ({section}) not supported")
                drop_rest = section == "lints" or section.endswith("dev-dependencies") or section == "dev-dependencies"
                if not drop_rest:
                    out.append(line)
                continue
            if drop_rest:
                continue
            if section == "package":
                km = KEY_PATH_RE.match(line)
                if km and km.group(2) == "workspace" and km.group(3).strip() == "true":
                    key = km.group(1)
                    if key not in ws.pkg:
                        raise SystemExit(f"{pkg}: workspace.package has no {key}")
                    out.append(f"{key} = {toml_scalar(ws.pkg[key])}")
                    continue
                if "workspace = true" in line or "workspace=true" in line:
                    raise SystemExit(f"{pkg}: unsupported package inheritance line: {line!r}")
                out.append(line)
                continue
            if section and DEP_SECTION_RE.match(section):
                km = KEY_PATH_RE.match(line)
                if km and km.group(2) == "workspace" and km.group(3).strip() == "true":
                    key = km.group(1)
                    res = self.resolve(ws, key, {"workspace": True}, f"{pkg} ({outdir})")
                    if res == "__DROP__":
                        continue
                    out.append(f"{key} = {inline_table(res)}")
                    continue
                dm = re.match(r"^([A-Za-z0-9_.-]+)\s*=\s*(.+?)\s*$", line)
                if dm:
                    key, rhs = dm.group(1), dm.group(2)
                    if key in dropped:
                        continue
                    try:
                        val = parse_value(rhs)
                    except Exception:
                        out.append(line)
                        continue
                    if isinstance(val, dict):
                        res = self.resolve(ws, key, val, f"{pkg} ({outdir})")
                        if res == "__DROP__":
                            continue
                        if res != val:
                            out.append(f"{key} = {inline_table(res)}")
                            continue
                    out.append(line)
                    continue
                out.append(line)
                continue
            if section == "features":
                fm = re.match(r"^([A-Za-z0-9_-]+)\s*=\s*\[(.*)\]\s*$", line.strip())
                if fm and dropped:
                    name, inner = fm.group(1), fm.group(2)
                    items = re.findall(r'"([^"]*)"', inner)
                    kept = [x for x in items if not any(x == "dep:" + d for d in dropped)]
                    out.append(f'{name} = [' + ", ".join('"' + x + '"' for x in kept) + "]")
                    continue
            out.append(line)
        return "\n".join(out) + "\n"

    def run(self, out_dir):
        out = Path(out_dir)
        if out.exists():
            shutil.rmtree(out)
        out.mkdir(parents=True)
        processed = set()
        while True:
            todo = [k for k in self.order if k not in processed]
            if not todo:
                break
            k = todo[0]
            processed.add(k)
            ws, rel, outdir, pkg = self.selected[k]
            src = ws.src_dir(rel)
            dst = out / outdir
            if dst.exists():
                raise SystemExit(f"vendor output dir collision: {outdir}")
            shutil.copytree(src, dst, ignore=shutil.ignore_patterns("target", ".git"))
            dropped = self.collect(ws, rel, outdir, pkg)
            manifest_path = dst / "Cargo.toml"
            manifest_path.write_text(self.rewrite_manifest(ws, rel, outdir, pkg, dropped))
            print(f"vendored {outdir:24} <- {ws.name}/{rel}" + (f" (dropped optional: {', '.join(sorted(dropped))})" if dropped else ""))
            # collect() may have queued more crates while writing; loop picks them up
        for ws in self.workspaces:
            lic_prefix = "craft-libs-" if ws.prefix else ""
            for pat in ("LICENSE*", "NOTICE*", "ATTRIBUTION*"):
                for f in ws.root.glob(pat):
                    if f.is_file():
                        target = out / (lic_prefix + f.name)
                        if not target.exists():
                            shutil.copy2(f, target)
        names = sorted(v[2] for v in self.selected.values())
        print(f"vendored {len(names)} crate(s) into {out}: {', '.join(names)}")


def rewrite_to_path(base, outdir):
    """Turn a resolved dep table into `{ path = "../<outdir>", ... }` keeping features etc."""
    res = {}
    res["path"] = "../" + outdir
    for k, v in base.items():
        if k in ("workspace", "path", "git", "rev", "tag", "branch", "package", "features", "default-features", "optional"):
            continue
        if k == "version":
            continue
        res[k] = v
    # keep a stable order: path, package, default-features, features, optional
    ordered = {"path": res.pop("path")}
    if "package" in base:
        ordered["package"] = base["package"]
    if "default-features" in base:
        ordered["default-features"] = base["default-features"]
    if "features" in base:
        ordered["features"] = base["features"]
    if "optional" in base:
        ordered["optional"] = base["optional"]
    ordered.update(res)
    return ordered


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--upstream", required=True, help="upstream repo checkout root")
    ap.add_argument("--crates", required=True, help="comma separated crate directory names under crates/")
    ap.add_argument("--out", required=True, help="vendor output directory")
    ap.add_argument("--exclude", default="", help="comma separated crate dirs to refuse (safety)")
    ap.add_argument(
        "--extra-workspace",
        action="append",
        default=[],
        metavar="URL@REV=CHECKOUT",
        help="extra git workspace checkout (e.g. craft-libs) used to vendor git dependencies",
    )
    a = ap.parse_args()

    up_ws = Workspace("upstream", a.upstream)
    extra = []
    for item in a.extra_workspace:
        spec, _, path = item.rpartition("=")
        url, _, rev = spec.rpartition("@")
        if not url or not rev or not path:
            raise SystemExit(f"bad --extra-workspace {item!r}; want URL@REV=CHECKOUT")
        repo_name = url.rstrip("/").rsplit("/", 1)[-1]
        if repo_name.endswith(".git"):
            repo_name = repo_name[:-4]
        prefix = "craft-" if repo_name == "craft-libs" else repo_name + "-"
        w = Workspace("extra:" + Path(path).name[-12:], path, prefix=prefix)
        w.url = url
        w.rev = rev
        extra.append(w)
    vend = Vendorer(up_ws, extra)
    excluded = {x for x in a.exclude.split(",") if x}
    for c in [x.strip() for x in a.crates.split(",") if x.strip()]:
        if c in excluded:
            raise SystemExit(f"refusing excluded crate {c}")
        rel = "crates/" + c
        if not (up_ws.src_dir(rel) / "Cargo.toml").exists():
            raise SystemExit(f"upstream crate dir not found: {up_ws.src_dir(rel)}")
        m = read_toml(up_ws.src_dir(rel) / "Cargo.toml")
        pkg = m.get("package", {}).get("name", c)
        vend.queue(up_ws, rel, c, pkg)
    vend.run(a.out)


if __name__ == "__main__":
    sys.exit(main())
