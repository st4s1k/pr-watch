"""Save's check of every field of config.json (the dashboard's Settings and setup page, the health check, Undo last
save): each field by its rule (fields.py), the lists' rows by theirs (rows.py), and a field left out, null or empty
takes its default. What other parts keep comes in from the top (SaveParts; bin/setup.py validate() wires them): their
fields' rules, automatic review's settings, the update branch, and GitHub's checks."""
from __future__ import annotations

import os
import sys
from typing import Any, Callable, Dict, NamedTuple, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from settings.defaults import DEFAULTS  # noqa: E402
from settings.fields import Rule, creatable, rule_broken, whole  # noqa: E402
from settings.hours import hhmm, hours_of, hours_on  # noqa: E402
from settings.rows import repo_problem, review_rules  # noqa: E402
from settings.rules import LEVEL_NAMES, ON_BY_DEFAULT, RULE_SWITCHES  # noqa: E402
from settings.switches import moved  # noqa: E402

Errors = Dict[str, str]                                # {field: what it says under it}


class SaveParts(NamedTuple):
    """What Save's check takes of the other parts (bin/setup.py gives them): every field's rule (fields.FIELDS and
    the fields other parts keep), automatic review's settings as Save keeps them (bin/reviewsave.py cleaned(raw,
    given, number, check)), what is wrong with a config's update branch (None: this copy has it), and GitHub's checks
    of a clean config (each repo readable, gh logged in as you)."""
    rules: Dict[str, Rule]
    auto_review: Callable[..., Dict[str, Any]]
    branch: Callable[[Dict[str, Any]], Optional[str]]
    github: Callable[[Dict[str, Any]], Errors]


def validate(host: Host, parts: SaveParts, raw: Dict[str, Any], remote: bool = True) -> Tuple[Errors, Dict[str, Any]]:
    """Returns (errors {field: message}, cleaned config). Field names match the Settings form. A field left out,
    null or empty takes its default (defaults.py; a feature's block, its own from the host's settings point), which
    the cleaned config then holds: only a wrong value is an error. remote=False asks GitHub nothing (the health check,
    and Settings when it opens): the shape only."""
    blocks = host.settings()
    errors: Errors = {}
    raw = moved(raw)                                    # a form from before every switch was {"on": …}
    clean = {key: value for key, value in dict(raw).items() if not key.startswith("_")}

    def given(key, source=raw, defaults=DEFAULTS):   # left out, null, "" or only spaces: its default
        value = source.get(key)
        return defaults[key] if value is None or isinstance(value, str) and not value.strip() else value

    def text(key):
        value = str(raw.get(key) or "").strip() or DEFAULTS[key]
        clean[key] = value
        return value

    def check(field, value):                              # the field's rule, as the page checks it as you type
        problem = rule_broken(parts.rules[field], value)
        if problem:
            errors[field] = problem
        return not problem

    def number(field, source=raw, defaults=DEFAULTS):   # a whole number; empty: its default
        value = given(field.split(".")[-1], source, defaults)
        return whole(value) if check(field, value) else value
    text("title")
    github_host = text("github_host")
    check("github_host", github_host)
    check("me", text("me"))
    check("label", text("label"))
    clean["check_interval"] = number("check_interval")
    for switch in ("auto_update", "update_beta", "update_show_whats_new", "session_list",
                   "phone_access"):
        clean[switch] = bool(given(switch))
    if not creatable(text("tickets_dir")):
        errors["tickets_dir"] = "cannot be created here"
    site = text("jira_site").rstrip("/")
    clean["jira_site"] = site
    check("jira_site", site)
    text("jira_team")
    refs = raw.get("reference_repos") or []
    if isinstance(refs, str):
        refs = [line.strip() for line in refs.splitlines() if line.strip()]
    missing = [path for path in refs if not os.path.isdir(os.path.expanduser(path))]
    real = [os.path.realpath(os.path.expanduser(path)) for path in refs]
    twice = [path for index, path in enumerate(refs) if real[index] in real[:index]]
    if missing:
        errors["reference_repos"] = "not found: " + ", ".join(missing)
    elif twice:
        errors["reference_repos"] = "listed twice: " + ", ".join(twice)
    clean["reference_repos"] = refs
    skips = raw.get("approval_skip_checks") or []
    if isinstance(skips, str):
        skips = [line for line in skips.splitlines() if line.strip()]
    if isinstance(skips, list) and all(isinstance(name, str) and name.strip() for name in skips):
        clean["approval_skip_checks"] = [name.strip() for name in skips]
    else:
        errors["approval_skip_checks"] = "check names, one per line"
    clean["auto_review"] = parts.auto_review(raw, given, number, check)   # automatic review's (bin/reviewsave.py)
    clean["review_level"] = level = str(given("review_level")).strip()
    check("review_level", level)
    for key in ("notifications", "auto_approve", *ON_BY_DEFAULT, "auto_rebase", "auto_fix", "auto_push", "ask_again",
                "post_every_reply", "solve_conflicts"):                # each {"on": …}: left out, its default
        switch = raw[key] if isinstance(raw.get(key), dict) else {}
        clean[key] = {part: given(part, switch, DEFAULTS[key]) is True for part in DEFAULTS[key]}
    groups, rules, problem = review_rules(raw)
    clean["groups"], clean["rules"] = groups, rules
    if problem:
        errors[problem[0]] = problem[1]
    hours = hours_of(raw)                                   # a config from before: auto_review.hours, moved here
    working: Dict[str, Any] = {"on": hours_on(raw)}         # off: always working; the times are kept
    clean["working_hours"] = working
    for key in ("from", "to"):
        value = given(key, hours, DEFAULTS["working_hours"])
        working[key] = hhmm(value) or value
        check(f"working_hours.{key}", value)
    clean["after_hours_interval"] = number("after_hours_interval")
    for name, defaults in blocks.items():                 # each feature's block, each key given or its default; a key
        told = raw[name] if isinstance(raw.get(name), dict) else {}   # its block no longer names is dropped
        numbers = [field.split(".", 1)[1] for field, rule in parts.rules.items()
                   if field.startswith(name + ".") and "least" in rule]   # errors.still_failing_minutes, tickets.at_once
        clean[name] = {key: number(f"{name}.{key}", told, defaults) if key in numbers else given(key, told, defaults)
                       for key in defaults}
    check("auto_merge.method", clean["auto_merge"]["method"])   # bin/automerge/'s rule
    clean["update_check_interval"], clean["merged_keep"] = number("update_check_interval"), number("merged_keep")
    clean["keep_logs_days"] = number("keep_logs_days")
    branch = text("update_branch")
    if check("update_branch", branch) and branch:
        wrong = parts.branch(dict(clean, update_branch=branch))
        if wrong:
            errors["update_branch"] = wrong
    repos, names = [], set()
    for index, entry in enumerate(raw.get("repos") or []):
        repo = str(entry.get("repo", "")).strip()
        name = str(entry.get("name", "") or repo.split("/")[-1]).strip()
        repo_host = str(entry.get("host", "") or "").strip()
        field = f"repos.{index}"
        problem_of_repo = repo_problem(repo, name, repo_host, names)
        if problem_of_repo:
            errors[field] = problem_of_repo
        names.add(name)
        cleaned: Dict[str, Any] = {"repo": repo, "name": name}   # "blocker" (the old Stale-main guard) is dropped
        if entry.get("auto_review") is False:                 # on is the default and is not written
            cleaned["auto_review"] = False
        if entry.get("review_level") in LEVEL_NAMES:          # this repo's own review settings (its repo layer)
            cleaned["review_level"] = entry["review_level"]
        for key in RULE_SWITCHES:
            if isinstance(entry.get(key), bool):
                cleaned[key] = entry[key]
        rebasing = entry["auto_rebase"] if isinstance(entry.get("auto_rebase"), dict) else {}
        rebase_check = str(rebasing.get("check") or "").strip()
        if rebase_check:                                      # Auto-rebase's check, run before its push; an "on" an
            cleaned["auto_rebase"] = {"check": rebase_check}  # earlier version wrote (its switch per repo) is dropped
        folder = str(entry.get("folder", "") or "").strip()
        if folder:                                            # where its background reviews run; optional
            cleaned["folder"] = folder
            if not os.path.exists(os.path.join(os.path.expanduser(folder), ".git")) and field not in errors:
                errors[field] = f"local folder: {folder} is not a git folder"
        if repo_host and repo_host != github_host:
            cleaned["host"] = repo_host
        if str(entry.get("me", "") or "").strip() and entry["me"].strip() != clean.get("me"):
            cleaned["me"] = entry["me"].strip()
        repos.append(cleaned)
    if not repos:
        errors["repos"] = "add at least one repo"
    clean["repos"] = repos
    if remote and not errors:                             # only ask GitHub once the shape is right
        errors.update(parts.github(clean))
    return errors, clean
