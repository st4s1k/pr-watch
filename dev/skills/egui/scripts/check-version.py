#!/usr/bin/env python3
"""Says whether the egui skill's references are for the latest published egui crates (crates.io).

Run with no argument when the skill loads: one line, current or STALE with what to do. Always exits 0, so the
skill always loads; offline, it says so and the references stand. It also says when this repo's Cargo files use an
older egui than the references describe. `--accept` stamps references/VERSIONS with the latest versions, after the
references were rewritten for them. Versions compare by minor (0.37), since egui breaks its API per minor.
"""
import json
import pathlib
import re
import subprocess
import sys
import urllib.request

CRATES = ("egui", "eframe", "egui_extras", "egui_kittest", "egui_plot")
SKILL = pathlib.Path(__file__).resolve().parent.parent
STAMP = SKILL / "references" / "VERSIONS"


def minor(v):
    m = re.match(r"\D*(\d+)\.(\d+)", v or "")
    return f"{m.group(1)}.{m.group(2)}" if m else None


def latest():
    """crate -> latest stable version on crates.io; {} when offline"""
    out = {}
    for c in CRATES:
        req = urllib.request.Request(f"https://crates.io/api/v1/crates/{c}", headers={"User-Agent": "pr-watch-egui-skill"})
        with urllib.request.urlopen(req, timeout=5) as r:
            out[c] = json.load(r)["crate"]["max_stable_version"]
    return out


def used():
    """crate -> minors this repo's Cargo.lock and Cargo.toml files use, outside target/ folders"""
    top = subprocess.run(["git", "-C", str(SKILL), "rev-parse", "--show-toplevel"], capture_output=True, text=True)
    if top.returncode:
        return {}
    found = {}
    for p in pathlib.Path(top.stdout.strip()).rglob("Cargo.*"):
        if "target" in p.parts or p.name not in ("Cargo.lock", "Cargo.toml"):
            continue
        text = p.read_text(errors="ignore")
        if p.name == "Cargo.lock":
            pairs = re.findall(r'name = "([\w-]+)"\nversion = "([^"]+)"', text)
        else:
            pairs = [(n, a or b) for n, a, b in re.findall(
                r'^\s*([\w-]+)\s*=\s*(?:"([^"]+)"|\{[^}]*version\s*=\s*"([^"]+)")', text, re.M)]
        for name, v in pairs:
            if name in CRATES and minor(v):
                found.setdefault(name, set()).add(minor(v))
    return found


def stamped():
    return dict(l.split() for l in STAMP.read_text().splitlines() if l.strip()) if STAMP.exists() else {}


def main():
    try:
        new = latest()
    except Exception as e:
        new, offline = {}, e
    if "--accept" in sys.argv:
        if not new:
            print(f"egui skill: offline ({offline}); nothing stamped.")
            return
        STAMP.write_text("".join(f"{c} {minor(new[c])}\n" for c in CRATES))
        print("egui skill: references stamped for " + ", ".join(f"{c} {minor(new[c])}" for c in CRATES))
        return
    had = stamped()
    refs = ", ".join(f"{c} {v}" for c, v in had.items())
    lines = []
    if not new:
        lines.append(f"egui skill: crates.io not reached ({offline}); references are for {refs}.")
    else:
        stale = [c for c in CRATES if minor(new[c]) != had.get(c)]
        if stale:
            lines.append("egui skill: STALE. Newer on crates.io: " + "; ".join(f"{c} {new[c]} (references: {had.get(c, 'none')})" for c in stale)
                         + ". Refresh now, then go on: for each, get its source with `curl -sL https://static.crates.io/crates/<crate>/<crate>-<version>.crate"
                         + " | tar xz -C <a scratch folder>`, read its CHANGELOG.md and src/, rewrite " + f"{SKILL}/references/ and the Versions line"
                         + f" of SKILL.md, run {SKILL}/scripts/check-version.py --accept, and commit the skill.")
        else:
            lines.append(f"egui skill: current, references match the latest on crates.io ({refs}).")
    behind = [f"{c} {'/'.join(sorted(v))}" for c, v in used().items() if had.get(c) and max(v) != had[c]]
    if behind:
        lines.append("This repo's Cargo files use " + ", ".join(behind) + ", not the references' version: mind the differences, or move the crate up.")
    print("\n".join(lines))


if __name__ == "__main__":
    try:
        main()
    except Exception as e:  # never stop the skill from loading
        print(f"egui skill: version check failed ({e}); compare references/VERSIONS with crates.io by hand.")
