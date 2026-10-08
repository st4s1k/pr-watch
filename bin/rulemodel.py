"""Settings → Repos & rules as a table (DECISIONS.md, "Settings resolve per repo and author"): what a check finds on
each rule (never applies, disagrees with, changes nothing, and the plain "wins over": the anomalies of a firewall's
rule table, Al-Shaer & Hamed 2004) and the effective settings grid, repos down and authors across, each cell with the
rule that decided it. Exact, as the watched repos and the groups' members are known, and computed with the one
resolution there is (prsettings.matching()). PAGE: the words the page draws the four groups and refuses a drag with.
Plain functions of an expanded config: no file, no GitHub (POST /api/rules/check asks them for the form as edited)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from prsettings import (AUTO, GLOBAL, LEVEL_NAMES, LEVELS, OWN, RULE_KEYS, RULE_SWITCHES, SWITCH,  # noqa: E402
                        global_values, groups_of, matching, rule_rank, rule_repo, values_of)

WORDS = {"auto_approve": ("approval", "auto", "manual", "Approve by itself when nothing is outstanding"),   # a setting
         "suggest_conflicts": ("conflicts", "on", "off", "Suggest how to resolve conflicts with main"),   # in a rule's
         "investigate_checks": ("checks", "on", "off", "Investigate failing checks")}   # sentence: its word, on, off, said
GROUPS = [  # the list's groups, the most specific on top: (key, title, its line, the ranks it holds, logins first)
    ("pair", "Repo + author", "wins over everything below", (5, 4)),
    ("authors", "Authors", "wins over Each repo and Everyone · a login above a group", (3, 2)),
    ("repo", "Each repo", "wins over Everyone", (1,)),
    ("everyone", "Everyone", "the fallback: what a PR gets when nothing above says otherwise", (0,)),
]
HELP = ("Higher wins: a more specific rule always sits above; where two of the same kind overlap, drag the one that "
        "should win up. Built-in rules are the dashboard's switches; change either, it is the same setting.")
KIND = {0: "the fallback (Everyone)", 1: "a rule on a repo", 2: "a rule on a group", 3: "a rule on a login",
        4: "a rule on a repo and a group", 5: "a rule on a repo and a login"}
STAYS = {5: "Repo + author", 4: "Repo + author", 3: "Authors", 2: "Authors", 1: "Each repo"}
EVERYONE = "Everyone holds only the built-in rules: the dashboard's switches and Settings › Reviews."
WHOSE = {0: "Everyone's", 1: "a repo's", 2: "a group's", 3: "a login's", 4: "a repo and group", 5: "a repo and login"}
OFF = {SWITCH: "Review now only", GLOBAL: "Notify only"}   # a cell automatic review leaves: Review now passes only a repo's


def refused(rank, to):
    """Why a rule of `rank` may not be dropped among the rules of rank `to` ("" when it may: the same rank)."""
    if rank == to:
        return ""
    if to == 0:
        return EVERYONE
    if {rank, to} in ({2, 3}, {4, 5}):
        return "A login's rule always wins over a group's, wherever it sits: logins stay above groups."
    if rank in (2, 3) and to == 1:
        return "An author's rule always wins over a repo's, wherever it sits: it stays in Authors or Repo + author."
    how = "Pick an author in its words to move it." if rank == 1 else "Pick a repo in its words to move it." \
        if to > rank else "Clear its repo to move it." if to in (2, 3) else "Clear its author to move it."
    winner, loser = (rank, to) if rank > to else (to, rank)
    return f"{KIND[winner].capitalize()} always wins over {KIND[loser]}: it stays in {STAYS[rank]}. {how}"


PAGE = {"groups": [{"key": key, "title": title, "line": line, "ranks": list(ranks)} for key, title, line, ranks in GROUPS],
        "help": HELP, "levels": LEVELS, "words": WORDS,
        "refused": {f"{rank}>{to}": refused(rank, to) for rank in range(1, 6) for to in range(6) if rank != to}}


def short_repo(config, text):
    """A rule's repo as the list says it: the watched repo's short name, else the text as written."""
    text = str(text or "").strip()
    found = next((repo for repo in config["repos"] if rule_repo({"repo": text}, repo)), None)
    return found["name"] if found else text


def parts(values, keys=RULE_SWITCHES):
    return [f"{WORDS[key][0]} {WORDS[key][1 if values[key] else 2]}" for key in keys if key in values]


def sentence(config, rule):
    """A rule as one sentence: "In platform, PRs by mobile get Full review · approval manual"."""
    where = f"In {short_repo(config, rule['repo'])}, " if str(rule.get("repo") or "").strip() else ""
    who = str(rule.get("group") or rule.get("author") or "").strip() or "anyone"
    values = values_of(rule)
    if values.get("review_level") == "none":
        return f"{where}PRs by {who} are Not reviewed"
    words = " · ".join(([LEVEL_NAMES[values["review_level"]]] if "review_level" in values else []) + parts(values))
    return f"{where}PRs by {who} get {words or 'nothing of their own'}"


def builtin(config, source, name, key=None):
    """The sentence of a built-in rule: the switches, the settings in Reviews, a repo's own keys."""
    if source == SWITCH:
        return f"In {name}, Auto review off"
    if source == OWN:
        return f"In {name}, the repo's own settings in config.json"
    values = global_values(config)
    if key == AUTO:
        return f"Automatic review is {'on' if values[AUTO] else 'off'}"
    return "Reviews are " + " · ".join([LEVEL_NAMES[values["review_level"]]] + parts(values))


def said(config, layer, key=None):
    """The sentence of one layer of prsettings.matching()."""
    source = layer[3]
    return sentence(config, config["rules"][source]) if isinstance(source, int) else builtin(config, source, layer[1], key)


def columns(config):
    """The grid's authors across: a column per group with rules (a PR by a member of that group alone), per login
    named in a rule or in two groups with rules, then anyone else: [{"name", "login", "groups", "members"}]."""
    rules = [rule for rule in config.get("rules") or [] if isinstance(rule, dict) and rule_rank(rule)]
    groups = config.get("groups") if isinstance(config.get("groups"), dict) else {}
    ruled = [name for name in groups if any(str(rule.get("group") or "").strip() == name for rule in rules)]
    named = {str(rule["author"]).strip() for rule in rules
             if not str(rule.get("group") or "").strip() and str(rule.get("author") or "").strip()}
    members = {str(login).strip() for name in ruled for login in groups[name] or [] if str(login).strip()}
    their = {login: groups_of(config, login) & set(ruled) for login in members}
    own = sorted(named | {login for login, names in their.items() if len(names) > 1}, key=str.lower)
    apart = {login.lower() for login in own}
    found = [{"name": name, "login": None, "groups": {name}, "members": sorted(
        login for login, names in their.items() if names == {name} and login.lower() not in apart)} for name in ruled]
    found = [column for column in found if column["members"]]
    found += [{"name": login, "login": login, "groups": groups_of(config, login), "members": [login]} for login in own]
    return found + [{"name": "anyone else", "login": None, "groups": set(), "members": []}]


def setters(layers, key):
    return [layer for layer in layers if key in layer[2]]


def who(names, every):
    """The authors a finding is about: "mobile", "dotnet and java", "every author"."""
    names = [name for name in every if name in names]
    if len(names) == len(every):
        return "every author"
    shown = names[:3] + ([f"{len(names) - 3} more"] if len(names) > 3 else [])
    return ", ".join(shown[:-1]) + " and " + shown[-1] if len(shown) > 1 else shown[0]


def named_once(sentences, many, verb):
    """One sentence in quotes and `verb` ("decides"), or `many` and the verb for several ("the rules above it decide")."""
    return f'"{next(iter(sentences))}" {verb}' if len(sentences) == 1 else f"{many} {verb[:-1]}"


def won(winner, loser):
    """Why a rule of rank `winner` wins over one of rank `loser`, in the grid's hover."""
    if winner == loser:
        return "it sits higher in its group"
    if {winner, loser} in ({2, 3}, {4, 5}):
        return "a login's rule wins over a group's"
    if winner in (2, 3) and loser == 1:
        return "an author's rule wins over a repo's"
    return f"{WHOSE[winner]} rule wins over {WHOSE[loser]}" + ("" if loser in (1, 2, 3) else " rule")


def unmatched(config, rule):
    """Why a rule matches no PR at all."""
    if not rule_rank(rule):
        return "Never applies: it names no repo and no author."
    if str(rule.get("repo") or "").strip() and not any(rule_repo(rule, repo) for repo in config["repos"]):
        return f"Never applies: {rule['repo'].strip()} is not watched."
    if str(rule.get("group") or "").strip():
        return f"Never applies: {rule['group'].strip()} has no members."
    return "Never applies: it matches no PR here."


def findings(config, index, grid, every):
    """What the check finds on rule `index`: [{"kind": "never" | "nothing" | "disagrees" | "wins", "text"}]."""
    rule = config["rules"][index]
    mine = [(where, layers, next(layer for layer in layers if layer[3] == index))
            for where, layers in grid.items() if any(layer[3] == index for layer in layers)]
    if not mine:
        return [{"kind": "never", "text": unmatched(config, rule)}]
    wins, beaten, over, against = [], {}, {}, {}
    for (_, column), layers, own in mine:
        for key in sorted(own[2], key=lambda key: key == AUTO):   # the review settings first: their rule is named
            setting = setters(layers, key)
            place, top = setting.index(own), setting[-1]
            if top is not own:
                beaten.setdefault(said(config, top, key), key)
                if top[0] == own[0] and top[2][key] != own[2][key]:   # the same kind: the order decides
                    against.setdefault(said(config, top, key), set()).add(column)
                continue
            below = setting[place - 1]                  # the Everyone rules set every key: one is always below
            wins.append((said(config, below, key), below[2][key] == own[2][key], key))
            if below[2][key] != own[2][key] and below[3] != GLOBAL:
                over.setdefault(said(config, below, key), set()).add(column)
    if not wins:
        deciders = {text for text, key in beaten.items() if key != AUTO} or set(beaten)
        whom = who({column for (_, column), _, _ in mine}, every)
        return [{"kind": "never", "text": f"Never applies: {named_once(deciders, 'the rules above it', 'decides')} every "
                                          f"PR it matches ({whom})."}]
    if all(same for _, same, _ in wins) and not against:   # it loses to one of its kind: that says more
        givers = {text for text, _, key in wins if key != AUTO} or {text for text, _, _ in wins}
        return [{"kind": "nothing", "text": f"Changes nothing: {named_once(givers, 'the rules below it', 'already gives')} this."}]
    return [{"kind": "disagrees", "text": f'Disagrees with "{text}" for {who(names, every)}: the higher wins.'}
            for text, names in against.items()] + \
        [{"kind": "wins", "text": f'wins over "{text}" for {who(names, every)}'} for text, names in list(over.items())[:2]]


def defaults(config, index, grid):
    """{key: {"value", "from"}} of each setting rule `index` leaves to the rules below it, as its PRs get it: the value
    and where it comes from ("Settings › Reviews" or a rule in quotes), each None when they differ between its PRs."""
    found = {}
    for key in (key for key in RULE_KEYS if key not in values_of(config["rules"][index])):
        values, sources = set(), set()
        for layers in grid.values():
            place = next((at for at, layer in enumerate(layers) if layer[3] == index), None)
            if place is not None:
                below = setters(layers[:place], key)[-1]
                values.add(below[2][key])
                sources.add("Settings › Reviews" if below[3] == GLOBAL else f'"{said(config, below, key)}"')
        if not values:                                   # it matches no PR: what the settings in Reviews give
            values, sources = {global_values(config)[key]}, {"Settings › Reviews"}
        found[key] = {"value": next(iter(values)) if len(values) == 1 else None,
                      "from": next(iter(sources)) if len(sources) == 1 else None}
    return found


def cell(config, repo, column, layers):
    """One cell of the grid: {"level", "approve", "auto", "text", "where", "decided", "over"}."""
    wins = {key: setters(layers, key)[-1] for key in ("review_level", "auto_approve", AUTO)}
    level, auto = wins["review_level"][2]["review_level"], wins[AUTO][2][AUTO]
    key = AUTO if level != "none" and not auto else "review_level"
    decider = wins[key]
    lower = [layer for layer in setters(layers, key)[:-1] if layer[2][key] != decider[2][key]]
    over = None
    if lower:
        over = f'it wins over "{said(config, lower[-1], key)}": {won(decider[0], lower[-1][0])}'
    return {"level": level, "approve": bool(wins["auto_approve"][2]["auto_approve"]), "auto": auto,
            "text": "Not reviewed" if level == "none" else LEVEL_NAMES[level] if auto else OFF.get(decider[3], "Notify only"),
            "where": f"for {column['name']} in {repo['name']}", "decided": f"decided by: {said(config, decider, key)}",
            "over": over}


def table(config):
    """{"rules": [{"rank", "findings", "defaults"}] per config rule, "grid": {"repos", "columns", "cells", "approve"}}: the
    approval named once when it is the same in every Full review cell, else None (each cell says it)."""
    every = columns(config)
    grid = {(repo["name"], column["name"]): matching(config, repo, column["login"], column["groups"])
            for repo in config["repos"] for column in every}
    names = [column["name"] for column in every]
    rules = [{"rank": rule_rank(rule), "findings": findings(config, index, grid, names),
              "defaults": defaults(config, index, grid)} if isinstance(rule, dict)
             else {"rank": 0, "findings": [], "defaults": {}} for index, rule in enumerate(config.get("rules") or [])]
    shown = [[cell(config, repo, column, grid[(repo["name"], column["name"])]) for column in every]
             for repo in config["repos"]]
    approvals = {one["approve"] for row in shown for one in row if one["level"] == "full"}
    return {"rules": rules, "grid": {
        "repos": [repo["name"] for repo in config["repos"]],
        "columns": [{"name": column["name"], "members": column["members"],
                     "count": len(column["members"]) if column["login"] is None and column["groups"] else None}
                    for column in every],
        "cells": shown, "approve": ("auto" if approvals.pop() else "manual") if len(approvals) == 1 else None}}
