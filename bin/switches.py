"""The switches the dashboard, the menu-bar panel and pr-watch-ctl.sh flip in config.json (prwatch.py set-auto-review,
set-auto-rebase, set-auto-fix): Automatic review and Auto-rebase, each everywhere or for one repo, and Auto-fix,
everywhere only. A repo's switch is on unless turned off there: on is not written."""


def repo_review(entry, on):
    if on:
        entry.pop("auto_review", None)
    else:
        entry["auto_review"] = False


def repo_rebase(entry, on):                            # repos[].auto_rebase also holds its check command
    kept = {key: value for key, value in (entry.get("auto_rebase") or {}).items() if key != "on"}
    kept.update({} if on else {"on": False})
    entry.pop("auto_rebase", None)
    entry.update({"auto_rebase": kept} if kept else {})


# action: (config key, its field everywhere, the switch's name, a repo's setter (None: none per repo), what on adds)
SWITCHES = {"set-auto-review": ("auto_review", "enabled", "Automatic review", repo_review, ""),
            "set-auto-rebase": ("auto_rebase", "on", "Auto-rebase", repo_rebase,
                                ": your PRs behind main are rebased at the next check"),
            "set-auto-fix": ("auto_fix", "on", "Enable Auto-fix", None,
                             ": each of your PRs with open findings gets its own Auto-fix switch, off until you"
                             " turn it on")}


def flip(raw, action, on, name=None):
    """Sets the switch in raw (config.json as read) and returns the line to print; an unknown repo exits."""
    key, field, words, setter, more = SWITCHES[action]
    if name is None:
        raw[key] = dict(raw.get(key) if isinstance(raw.get(key), dict) else {}, **{field: on})
        return f"{words} on{more}" if on else f"{words} off"
    hits = [entry for entry in raw.get("repos") or [] if entry.get("name") == name or entry.get("repo") == name]
    if setter is None:
        raise SystemExit(f"{words} has no switch per repo")
    if not hits:
        raise SystemExit(f"unknown repo {name}")
    setter(hits[0], on)
    return f"{words} {'on' if on else 'off'} for {name}"
