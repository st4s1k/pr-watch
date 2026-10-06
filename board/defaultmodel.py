"""defaultmodel.py: which model "default" is for each runner's sessions, in words, for the dev board's session settings
("default (Opus 5.5)"; the maintainer: "devboard default should mention which default"). Known, not guessed:

  1. the model the latest session of that lane started with no --model ran on: runner/live.py keeps it from Claude
     Code's stream (its init event) in <answer>.model; run-queue.sh's session() writes <answer>.how, "default · …" on
     its first line and the lane (runner, bugs, tools) on its second
  2. before any such session: Claude Code's own setting, as PR Watch's bin/claudedefaults.py reads it: ANTHROPIC_MODEL
     in settings.json's "env", then in the environment, then settings.json's "model"
  3. neither: "" (the board says "not known yet")

A model in words: claude-opus-5-5 → "Opus 5.5", claude-haiku-4-5-20251001 → "Haiku 4.5", opus → "Opus", a [1m] after
it → " 1M".

Which effort "default" is, the same way ("default (xhigh)"; the maintainer, 2026-10-07: "why isn't the effort showing
default as well?"): the effort the latest session of that lane run with no --effort, on the lane's model, ran at
(live.py keeps it from the init event in <answer>.effort); before any, Claude Code's own setting for that model:
settings.json's modelSettings.<model id>.effortLevel, then its effortLevel; neither: "" (not known yet)."""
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


LANES = (("", "runner"), ("bugs", "bugs"), ("tools", "tools"))   # the settings' key and the .how file's lane


def from_sessions(lane, folder, part="model", model="default"):
    """What the latest session of <lane> ("runner", "bugs", "tools") run on the default kept of it, "" for none: part "model",
    the model one run with no --model ran on; part "effort", the effort one run with no --effort on <model> ran at."""
    for how in sorted(glob.glob(os.path.join(folder, "*.how")), reverse=True)[:LOOKED]:
        try:
            with open(how) as f:
                lines = f.read().splitlines()
            ran = [x.strip() for x in lines[0].split(" · ")] if lines else []
            if len(lines) < 2 or lines[1].strip() != lane or len(ran) < 2 or ran[0] != model:
                continue
            if part == "effort" and ran[1] != "default":
                continue
            with open(how[:-4] + "." + part) as f:
                kept = f.read().strip()
        except OSError:
            continue
        if kept:
            return kept
    return ""


def from_settings(claude_dir, env):
    """Claude Code's own model: ANTHROPIC_MODEL in its settings.json "env", then in <env>, then its "model"."""
    kept = settings_json(claude_dir)
    block = kept.get("env") if isinstance(kept.get("env"), dict) else {}
    return next((v.strip() for v in (block.get("ANTHROPIC_MODEL"), env.get("ANTHROPIC_MODEL"), kept.get("model"))
                 if isinstance(v, str) and v.strip()), "")


def settings_json(claude_dir):
    try:
        with open(os.path.join(claude_dir, "settings.json")) as f:
            kept = json.load(f)
    except (OSError, ValueError):
        kept = {}
    return kept if isinstance(kept, dict) else {}


def effort_setting(claude_dir, model_id):
    """Claude Code's own effort for <model id>: its settings.json modelSettings.<id>.effortLevel, then effortLevel."""
    kept = settings_json(claude_dir)
    per = kept.get("modelSettings") if isinstance(kept.get("modelSettings"), dict) else {}
    for key in (model_id, re.sub(r"\[\w+\]$", "", model_id)):
        one = per.get(key) if key else None
        if isinstance(one, dict) and isinstance(one.get("effortLevel"), str):
            return one["effortLevel"]
    return kept.get("effortLevel") if isinstance(kept.get("effortLevel"), str) else ""


def claude_dir_of(claude_dir):
    return claude_dir or os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude")


def words(sessions_folder, claude_dir=None, env=None):
    """{"": the runner's default in words, "bugs": the bug runner's, "tools": the tools runner's}; "" where it is not
    known yet."""
    claude_dir = claude_dir_of(claude_dir)
    own = name(from_settings(claude_dir, os.environ if env is None else env))
    return {key: name(from_sessions(lane, sessions_folder)) or own for key, lane in LANES}


def efforts(sessions_folder, settings, claude_dir=None, env=None):
    """{"": which effort the runner's "default" is, "bugs": the bug runner's, "tools": the tools runner's}, for the
    model each lane is set to (settings: runner/settings.py's read); "" where it is not known yet."""
    claude_dir = claude_dir_of(claude_dir)
    out = {}
    for key, lane in LANES:
        model = ((settings or {}).get(key) or {}).get("model") or "default"
        seen = from_sessions(lane, sessions_folder, "effort", model)
        model_id = from_sessions(lane, sessions_folder, "model", model) or (
            from_settings(claude_dir, os.environ if env is None else env) if model == "default" else "")
        out[key] = seen or (effort_setting(claude_dir, model_id) if model_id else "")
    return out
