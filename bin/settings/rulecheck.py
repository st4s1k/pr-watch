"""Settings → Repos & rules as a table (DECISIONS.md, "Settings resolve per repo and author"): what a check finds on
each rule (never applies, disagrees with, changes nothing, and the plain "wins over": the anomalies of a firewall's
rule table, Al-Shaer & Hamed 2004) and the effective settings grid, repos down and authors across, each cell with the
rule that decided it. Exact, as the watched repos and the groups' members are known, and computed with the one
resolution there is (rules.py matching()). PAGE: the words the page draws the four groups and refuses a drag with.
Plain functions of an expanded config: no file, no GitHub (POST /api/rules/check asks them for the form as edited)."""
from __future__ import annotations

import sys
from typing import Any, Collection, Dict, List, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings import switchhelp  # noqa: E402
from settings.rules import (ASK, GLOBAL, LEVEL_NAMES, LEVELS, OWN, REVIEWED, RULE_KEYS, RULE_SWITCHES,  # noqa: E402
                            Config, Layer, global_values, groups_of, matching, repo_values, rule_rank, rule_repo,
                            valid)

Grid = Dict[Tuple[str, str], List[Layer]]            # table()'s: (repo, column) -> its layers, matching()'s
WORDS = {"auto_approve": ("approval", "auto", "manual"),   # a setting in a rule's sentence: its word, on, off (its
         "suggest_conflicts": ("conflicts", "on", "off"),   # name, said when the picker is asked, is the table's)
         "investigate_checks": ("checks", "on", "off")}
GROUPS = [  # the list's groups, the most specific on top: (key, title, its line, the ranks it holds, logins first)
    ("pair", "Repo + author", "wins over everything below", (5, 4)),
    ("authors", "Authors", "wins over Each repo and Everyone · a login above a group", (3, 2)),
    ("repo", "Each repo", "wins over Everyone · the repo switches last", (1,)),
    ("everyone", "Everyone", "the fallback", (0,)),
]
HELP = ("Higher wins, everywhere. Each rule answers one question: how are these PRs reviewed? The switches are the "
        "defaults: the lowest line of their kind.")
VERBS = {"none": "are", ASK: "are reviewed"}          # an answer's verb in a sentence ("get" for the others), and its
SAID = {ASK: "only when you ask"}                     # word there where it is not its name in the menu
KIND = {0: "the fallback (Everyone)", 1: "a rule on a repo", 2: "a rule on a group", 3: "a rule on a login",
        4: "a rule on a repo and a group", 5: "a rule on a repo and a login"}
STAYS = {5: "Repo + author", 4: "Repo + author", 3: "Authors", 2: "Authors", 1: "Each repo"}
EVERYONE = "Everyone holds only the built-in rule: the Automatic review switch in Settings › Automation and Settings › Reviews."
WHOSE = {0: "Everyone's", 1: "a repo's", 2: "a group's", 3: "a login's", 4: "a repo and group", 5: "a repo and login"}


def refused(rank: int, to: int) -> str:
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
        "help": HELP, "levels": LEVELS,
        "words": {key: [*words, switchhelp.name(key)] for key, words in WORDS.items()}, "verbs": VERBS, "said": SAID,
        "refused": {f"{rank}>{to}": refused(rank, to) for rank in range(1, 6) for to in range(6) if rank != to}}


def short_repo(config: Config, text: Any) -> str:
    """A rule's repo as the list says it: the watched repo's short name, else the text as written."""
    text = str(text or "").strip()
    found = next((repo for repo in config["repos"] if rule_repo({"repo": text}, repo)), None)
    return found["name"] if found else text


def parts(values: Dict[str, Any], keys: Sequence[str] = RULE_SWITCHES) -> List[str]:
    return [f"{WORDS[key][0]} {WORDS[key][1 if values[key] else 2]}" for key in keys if key in values]


def answer(values: Dict[str, Any]) -> str:
    """What a rule's values say after "PRs": "get Full review · approval manual", "are Not reviewed", "are reviewed
    only when you ask · approval auto", "get nothing of their own"."""
    level = values.get("review_level")
    if level == "none":
        return f"{VERBS['none']} {LEVEL_NAMES['none']}"
    rest = " · ".join(parts(values))
    if level == ASK:
        return f"{VERBS[ASK]} {SAID[ASK]}" + (f" · {rest}" if rest else "")
    return "get " + (" · ".join(([LEVEL_NAMES[level]] if level else []) + parts(values)) or "nothing of their own")


def sentence(config: Config, rule: Dict[str, Any]) -> str:
    """A rule as one sentence: "In platform, PRs by mobile get Full review · approval manual"."""
    where = f"In {short_repo(config, rule['repo'])}, " if str(rule.get("repo") or "").strip() else ""
    who = str(rule.get("group") or rule.get("author") or "").strip() or "anyone"
    return f"{where}PRs by {who} {answer(valid(rule))}"


def builtin(config: Config, source: str, name: str) -> str:
    """The sentence of a built-in rule: a repo's (its switch and own keys: "In auth, PRs are reviewed only when you
    ask") or Everyone's (the Automatic review switch and the settings in Reviews)."""
    if source == OWN:
        repo = next(repo for repo in config["repos"] if repo["name"] == name)
        return f"In {name}, PRs {answer(repo_values(config, repo))}"
    return f"PRs {answer(global_values(config))}"


def said(config: Config, layer: Layer) -> str:
    """The sentence of one layer of rules.py matching()."""
    source = layer[3]
    return sentence(config, config["rules"][source]) if isinstance(source, int) else builtin(config, source, layer[1])


def columns(config: Config) -> List[Dict[str, Any]]:
    """The grid's authors across: a column per group with rules (a PR by a member of that group alone), per login
    named in a rule or in two groups with rules, then anyone else: [{"name", "login", "groups", "members"}]."""
    rules = [rule for rule in config.get("rules") or [] if isinstance(rule, dict) and rule_rank(rule)]
    groups = config["groups"] if isinstance(config.get("groups"), dict) else {}
    ruled = [name for name in groups if any(str(rule.get("group") or "").strip() == name for rule in rules)]
    named = {str(rule["author"]).strip() for rule in rules
             if not str(rule.get("group") or "").strip() and str(rule.get("author") or "").strip()}
    members = {str(login).strip() for name in ruled for login in groups[name] or [] if str(login).strip()}
    their = {login: groups_of(config, login) & set(ruled) for login in members}
    own = sorted(named | {login for login, names in their.items() if len(names) > 1}, key=str.lower)
    apart = {login.lower() for login in own}
    found: List[Dict[str, Any]] = [{"name": name, "login": None, "groups": {name}, "members": sorted(
        login for login, names in their.items() if names == {name} and login.lower() not in apart)} for name in ruled]
    found = [column for column in found if column["members"]]
    found += [{"name": login, "login": login, "groups": groups_of(config, login), "members": [login]} for login in own]
    return found + [{"name": "anyone else", "login": None, "groups": set(), "members": []}]


def setters(layers: List[Layer], key: str) -> List[Layer]:
    return [layer for layer in layers if key in layer[2]]


def who(names: Collection[str], every: List[str]) -> str:
    """The authors a finding is about: "mobile", "dotnet and java", "every author"."""
    names = [name for name in every if name in names]
    if len(names) == len(every):
        return "every author"
    shown = names[:3] + ([f"{len(names) - 3} more"] if len(names) > 3 else [])
    return ", ".join(shown[:-1]) + " and " + shown[-1] if len(shown) > 1 else shown[0]


def named_once(sentences: Collection[str], many: str, verb: str) -> str:
    """One sentence in quotes and `verb` ("decides"), or `many` and the verb for several ("the rules above it decide")."""
    return f'"{next(iter(sentences))}" {verb}' if len(sentences) == 1 else f"{many} {verb[:-1]}"


def won(winner: int, loser: int) -> str:
    """Why a rule of rank `winner` wins over one of rank `loser`, in the grid's hover."""
    if winner == loser:
        return "it sits higher in its group"
    if {winner, loser} in ({2, 3}, {4, 5}):
        return "a login's rule wins over a group's"
    if winner in (2, 3) and loser == 1:
        return "an author's rule wins over a repo's"
    return f"{WHOSE[winner]} rule wins over {WHOSE[loser]}" + ("" if loser in (1, 2, 3) else " rule")


def unmatched(config: Config, rule: Dict[str, Any]) -> str:
    """Why a rule matches no PR at all."""
    if not rule_rank(rule):
        return "Never applies: it names no repo and no author."
    if str(rule.get("repo") or "").strip() and not any(rule_repo(rule, repo) for repo in config["repos"]):
        return f"Never applies: {rule['repo'].strip()} is not watched."
    if str(rule.get("group") or "").strip():
        return f"Never applies: {rule['group'].strip()} has no members."
    return "Never applies: it matches no PR here."


def findings(config: Config, index: int, grid: Grid, every: List[str]) -> List[Dict[str, str]]:
    """What the check finds on rule `index`: [{"kind": "never" | "nothing" | "disagrees" | "wins", "text"}]."""
    rule = config["rules"][index]
    mine = [(where, layers, next(layer for layer in layers if layer[3] == index))
            for where, layers in grid.items() if any(layer[3] == index for layer in layers)]
    if not mine:
        return [{"kind": "never", "text": unmatched(config, rule)}]
    wins, beaten, over, against = [], set(), {}, {}
    for (_, column), layers, own in mine:
        for key in own[2]:
            setting = setters(layers, key)
            place, top = setting.index(own), setting[-1]
            if top is not own:
                beaten.add(said(config, top))
                if top[0] == own[0] and top[2][key] != own[2][key]:   # the same kind: the order decides
                    against.setdefault(said(config, top), set()).add(column)
                continue
            below = setting[place - 1]                  # the Everyone rule sets every key: one is always below
            wins.append((said(config, below), below[2][key] == own[2][key]))
            if below[2][key] != own[2][key] and below[3] != GLOBAL:
                over.setdefault(said(config, below), set()).add(column)
    if not wins:
        whom = who({column for (_, column), _, _ in mine}, every)
        return [{"kind": "never", "text": f"Never applies: {named_once(beaten, 'the rules above it', 'decides')} every "
                                          f"PR it matches ({whom})."}]
    if all(same for _, same in wins) and not against:   # it loses to one of its kind: that says more
        givers = {text for text, _ in wins}
        return [{"kind": "nothing", "text": f"Changes nothing: {named_once(givers, 'the rules below it', 'already gives')} this."}]
    return [{"kind": "disagrees", "text": f'Disagrees with "{text}" for {who(names, every)}: the higher wins.'}
            for text, names in against.items()] + \
        [{"kind": "wins", "text": f'wins over "{text}" for {who(names, every)}'} for text, names in list(over.items())[:2]]


def settings_place(key: str) -> str:
    """Where the setting of a rule's key sits in Settings: What a review may do in Reviews, a switch in Automation."""
    return "Settings › Reviews" if key == "review_level" else "Settings › Automation"


def defaults(config: Config, index: int, grid: Grid) -> Dict[str, Dict[str, Any]]:
    """{key: {"value", "from"}} of each setting rule `index` leaves to the rules below it, as its PRs get it: the value
    and where it comes from (settings_place(key) or a rule in quotes), each None when they differ between its PRs."""
    found = {}
    for key in (key for key in RULE_KEYS if key not in valid(config["rules"][index])):
        values, sources = set(), set()
        for layers in grid.values():
            place = next((at for at, layer in enumerate(layers) if layer[3] == index), None)
            if place is not None:
                below = setters(layers[:place], key)[-1]
                values.add(below[2][key])
                sources.add(settings_place(key) if below[3] == GLOBAL else f'"{said(config, below)}"')
        if not values:                                   # it matches no PR: what the settings in Reviews give
            values, sources = {global_values(config)[key]}, {settings_place(key)}
        found[key] = {"value": next(iter(values)) if len(values) == 1 else None,
                      "from": next(iter(sources)) if len(sources) == 1 else None}
    return found


def cell(config: Config, repo: Dict[str, Any], column: Dict[str, Any], layers: List[Layer]) -> Dict[str, Any]:
    """One cell of the grid: {"level", "approve", "auto", "text", "where", "decided", "over"}."""
    decider, approver = setters(layers, "review_level")[-1], setters(layers, "auto_approve")[-1]
    level = decider[2]["review_level"]
    lower = [layer for layer in setters(layers, "review_level")[:-1] if layer[2]["review_level"] != level]
    over = None
    if lower:
        over = f'it wins over "{said(config, lower[-1])}": {won(decider[0], lower[-1][0])}'
    return {"level": level, "approve": bool(approver[2]["auto_approve"]), "auto": level in REVIEWED,
            "text": LEVEL_NAMES[level], "where": f"for {column['name']} in {repo['name']}",
            "decided": f"decided by: {said(config, decider)}", "over": over}


def lost(config: Config, grid: Grid, source: str, name: Optional[str] = None) -> str:
    """The amber note of a built-in rule (source OWN of repo `name`, or GLOBAL) that never decides: "the rule above
    wins for every ops PR" when, for every PR it covers, the rules above it answer the review level and set each key of
    its own; else ""."""
    cells = [layers for (repo, _), layers in grid.items() if name is None or repo == name]
    if not cells:
        return ""
    above = set()
    for layers in cells:
        at = next(place for place, layer in enumerate(layers) if layer[3] == source)
        higher = layers[at + 1:]
        if any(not setters(higher, key) for key in {"review_level", *layers[at][2]}):
            return ""
        above.add(setters(higher, "review_level")[-1][3])
    where = f"every {name} PR" if name else "every PR"
    return f"the rule above wins for {where}" if len(above) == 1 else f"the rules above win for {where}"


def builtins(config: Config, grid: Grid) -> Dict[str, Any]:
    """What the built-in rules say beyond the form: each repo's answer while its switch is on (its own, else
    Everyone's) and the note of one that never decides (lost()): {"repos": {name: {"on", "note"}}, "everyone": {"note"}}."""
    everyone = global_values(config)["review_level"]
    return {"repos": {repo["name"]: {"on": repo_values(config, dict(repo, auto_review=True)).get("review_level", everyone),
                                     "note": lost(config, grid, OWN, repo["name"])} for repo in config["repos"]},
            "everyone": {"note": lost(config, grid, GLOBAL)}}


def table(config: Config) -> Dict[str, Any]:
    """{"rules": [{"rank", "findings", "defaults"}] per config rule, "builtins" (builtins()), "grid": {"repos",
    "columns", "cells", "approve"}}: the approval named once when it is the same in every Full review cell, else None
    (each cell says it)."""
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
    return {"rules": rules, "builtins": builtins(config, grid), "grid": {
        "repos": [repo["name"] for repo in config["repos"]],
        "columns": [{"name": column["name"], "members": column["members"],
                     "count": len(column["members"]) if column["login"] is None and column["groups"] else None}
                    for column in every],
        "cells": shown, "approve": ("auto" if approvals.pop() else "manual") if len(approvals) == 1 else None}}
