#!/usr/bin/env python3
"""Stamp per-app identity (bundleName, versionName/Code, labels, CMake target) into the ArkUI
project skeleton from apps.json. Idempotent."""
import argparse
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", required=True)
    ap.add_argument("--apps-json", default=str(HERE.parent / "apps.json"))
    ap.add_argument("--repo", default=str(HERE.parent))
    a = ap.parse_args()
    cfg = json.loads(Path(a.apps_json).read_text())[a.app]
    root = Path(a.repo)
    app = a.app
    proj = cfg.get("project") or app
    d = root / "apps" / proj

    app_json = d / "AppScope" / "app.json5"
    t = app_json.read_text()
    t = re.sub(r'"bundleName":\s*"[^"]*"', f'"bundleName": "{cfg["bundle"]}"', t)
    t = re.sub(r'"versionCode":\s*\d+', f'"versionCode": {cfg["vcode"]}', t)
    t = re.sub(r'"versionName":\s*"[^"]*"', f'"versionName": "{cfg["version"]}"', t)
    app_json.write_text(t)

    (d / "AppScope" / "resources" / "base" / "element" / "string.json").write_text(
        json.dumps({"string": [{"name": "app_name", "value": cfg["app_label"]}]}, indent=2) + "\n"
    )
    (d / "entry" / "src" / "main" / "resources" / "base" / "element" / "string.json").write_text(
        json.dumps(
            {
                "string": [
                    {"name": "module_desc", "value": f"{cfg['app_label']} native module"},
                    {"name": "EntryAbility_desc", "value": f"{cfg['app_label']} ArkUI workbench"},
                    {"name": "EntryAbility_label", "value": cfg["app_label"]},
                ]
            },
            indent=2,
        )
        + "\n"
    )
    pkg = d / "oh-package.json5"
    t = pkg.read_text()
    t = re.sub(r'"name":\s*"[^"]*"', f'"name": "{proj}-ohos"', t)
    t = re.sub(r'"version":\s*"[^"]*"', f'"version": "{cfg["version"]}"', t)
    t = re.sub(r'"description":\s*"[^"]*"', f'"description": "{cfg["app_label"]} on OpenHarmony (ArkUI + upstream Rust core)"', t)
    pkg.write_text(t)

    cm = d / "entry" / "src" / "main" / "cpp" / "CMakeLists.txt"
    t = cm.read_text()
    t = t.replace("wordcraft", proj)
    t = t.replace("WORDCRAFT", proj.upper())
    cm.write_text(t)

    # drop any stale prebuilt staticlib from the reference checkout
    pre = d / "entry" / "src" / "main" / "cpp" / "prebuilt"
    pre.mkdir(parents=True, exist_ok=True)
    for f in pre.glob("*.a"):
        if f.name != f"lib{cfg.get('bridge') or proj}_bridge.a":
            f.unlink()
    print(f"configured apps/{proj} ({app}): {cfg['bundle']} {cfg['version']} ({cfg['vcode']})")


if __name__ == "__main__":
    main()
