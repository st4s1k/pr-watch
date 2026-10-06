"""defaultmodel.py: which model "default" is for each runner's sessions, in words, for the dev board's session settings
("default (Opus 5.5)"; the maintainer: "devboard default should mention which default"). Known, not guessed:

  1. the model the latest session of that lane started with no --model ran on: runner/live.py keeps it from Claude
     Code's stream (its init event) in <answer>.model; run-queue.sh's session() writes <answer>.how, "default · …" on
     its first line and the lane (runner, bugs) on its second
  2. before any such session: Claude Code's own setting, as PR Watch's bin/claudedefaults.py reads it: ANTHROPIC_MODEL
     in settings.json's "env", then in the environment, then settings.json's "model"
  3. neither: "" (the board says "not known yet")

A model in words: claude-opus-5-5 → "Opus 5.5", claude-haiku-4-5-20251001 → "Haiku 4.5", opus → "Opus", a [1m] after
it → " 1M"."""
import glob
import json
import os
import re

MODEL_ID = re.compile(r"(?:[\w.-]+\.)?claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?(?:-v\d+(?::\d+)?)?")
LOOKED = 400                                           # the latest answers looked at, newest first


def name(model):
    """A model id or alias in words; "" for none."""
    text = str(model or "").strip()
    big = re.search(r"\[(\d+)m\]$", text, re.I)
    text = re.sub(r"\[\w+\]$", "", text)
    found = MODEL_ID.fullmatch(text)
    if found:
        family, major, minor = found.groups()
        words = f"{family.title()} {major}" + (f".{minor}" if minor else "")
    else:
        words = text.capitalize() if text.isalpha() else text
    return words + (f" {big.group(1)}M" if big and words else "")


def from_sessions(lane, folder):
    """The model the latest session of <lane> ("runner" or "bugs") that ran on the default ran on; "" for none."""
    for how in sorted(glob.glob(os.path.join(folder, "*.how")), reverse=True)[:LOOKED]:
        try:
            with open(how) as f:
                lines = f.read().splitlines()
            if len(lines) < 2 or not lines[0].startswith("default ·") or lines[1].strip() != lane:
                continue
            with open(how[:-4] + ".model") as f:
                model = f.read().strip()
        except OSError:
            continue
        if model:
            return model
    return ""


def from_settings(claude_dir, env):
    """Claude Code's own model: ANTHROPIC_MODEL in its settings.json "env", then in <env>, then its "model"."""
    try:
        with open(os.path.join(claude_dir, "settings.json")) as f:
            kept = json.load(f)
    except (OSError, ValueError):
        kept = {}
    kept = kept if isinstance(kept, dict) else {}
    block = kept.get("env") if isinstance(kept.get("env"), dict) else {}
    return next((v.strip() for v in (block.get("ANTHROPIC_MODEL"), env.get("ANTHROPIC_MODEL"), kept.get("model"))
                 if isinstance(v, str) and v.strip()), "")


def words(sessions_folder, claude_dir=None, env=None):
    """{"": the runner's default in words, "bugs": the bug runner's}; "" where it is not known yet."""
    claude_dir = claude_dir or os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude")
    own = name(from_settings(claude_dir, os.environ if env is None else env))
    return {key: name(from_sessions(lane, sessions_folder)) or own for key, lane in (("", "runner"), ("bugs", "bugs"))}
