#!/usr/bin/python3
"""An error the moment two parts disagree about who owns a PR's next step (source "state machine", Errors): the parts
are the card's owner (bin/owners.py), the guard's grants (bin/guard/: what a session is lent, the base PR Watch rebased
onto), a handed change's owner (bin/handed/) and the session list (bin/devstart.py). Each rule is one function of the
facts that gives [(clash id, words)]; report_new() reports each new clash once and clears one that is gone, in
<state_dir>/clashes.json ({clash id: words}). The hand rules run at each check (check()); the card's rule when a card is
built (card(), dashboard/mine.py). Nothing here changes any owner: it only says the parts disagree, so the owners can be
fixed (the ticket state machine, step 1).

Seen 2026-10-20 on a PR of a team repo: PR Watch handed a rebase the session was not lent, the guard kept a base PR
Watch had handed away, and the card said "you" while the fix session lived and waited on PR Watch."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import devstart  # noqa: E402
import handgrants  # noqa: E402
import selfreview  # noqa: E402
from core import files, log, statemachine  # noqa: E402
from guard import api as guard  # noqa: E402
from handed import api as handed  # noqa: E402
from health import api as health  # noqa: E402

SOURCE = "state machine"
FILE = "clashes.json"
HINT = "Nothing for you to do: logged so the owners can be fixed."
NO_NAME = "the fix session"
HAND_NOT_LENT, BASE_KEPT, CARD_YOU = "hand-not-lent", "base-kept", "card-you"   # the first word of a clash's id


def fix_sessions(config):
    """{PR key: the name of its session} of each fix session of PR Watch's that runs on a PR now."""
    return {record["pr"]: record.get("name") or NO_NAME for record in devstart.read(config).values()
            if health.live(record) is not False and record.get("pr")}


def _sessions(config, keys):
    """{PR key: [(its session's name, what it is given after its launch: its grants file)]} for each of `keys`."""
    records = list(devstart.read(config).values())
    return {key: [(record.get("name") or NO_NAME, files.read_tables(devhands.grants_path(config, record["session"])))
                  for record in records
                  if record.get("pr") == key and health.live(record) is not False and record.get("session")]
            for key in keys}


def _branches(config, keys):
    """{PR key: the branch of its PR} as its private review's record has it."""
    found = {}
    for key in keys:
        name, _, number = key.rpartition("#")
        found[key] = (selfreview.read(config, name, number) or {}).get("branch")
    return found


def hand_not_lent(facts):
    """An open hand that asks for a command its session is not lent: the session will be refused, and sit idle."""
    found = []
    for key, changes in facts["hands"].items():
        for change_id, change in changes.items():
            wanted = handgrants.wanted(change.get("what") or "")
            for name, given in facts["sessions"].get(key, []):
                lent = ((given.get(guard.ALLOW) or {}).get(key) or {}).get("commands") or []
                missing = [words for words in wanted if words not in lent]
                if missing:
                    found.append((f"{HAND_NOT_LENT} {key} {change_id}", f"{key}: {change_id} hands {name} a command it "
                                                                      f"is not lent: {' '.join(missing[0])}"))
                    break
    return found


def base_kept(facts):
    """An open hand that names a rebase, while the guard still holds the base PR Watch rebased the PR's branch onto
    (another PR's branch in the session's file is no clash)."""
    found = []
    for key, changes in facts["hands"].items():
        for change_id, change in changes.items():
            if not handgrants.REBASE.search(change.get("what") or ""):
                continue
            for name, given in facts["sessions"].get(key, []):
                base = (given.get(guard.BASES) or {}).get(facts["branches"].get(key))
                if base:
                    base = str(base)[:7]
                    found.append((f"{BASE_KEPT} {key} {change_id}", f"{key}: {change_id} hands the rebase to {name}, "
                                                                  f"but the guard still holds base {base} PR Watch "
                                                                  "rebased onto"))
                    break
    return found


def card_says_you(facts):
    """The card says you own the next step, while a fix session of PR Watch's runs on the PR."""
    key, fixers, tell = facts["key"], facts["fixers"], facts["tell"]
    waits_on_you = tell.get("state") == "held" or (tell.get("told") or {}).get("status") == "held"
    if facts["fixer"] != "you" or key not in fixers or not tell or waits_on_you:
        return []                                      # no open work, or the session's message waits for your approval
    return [(f"{CARD_YOU} {key} fixer", f"{key}: the card says you own the next step, but its fix session "
                                      f"{fixers[key]} runs on it")]


HAND_RULES = ((HAND_NOT_LENT, hand_not_lent), (BASE_KEPT, base_kept))   # (id prefix, rule of the hands' facts)
CARD_RULES = ((CARD_YOU, card_says_you),)                                # (id prefix, rule of one card's facts)


def report_new(host, state_dir, found, kinds):
    """Each clash of `found` ([(id, words)]) not kept yet is one error; each kept clash whose id starts with one of
    `kinds` and is not found now works again, and goes. Kept in FILE, under its lock."""
    where, now = os.path.join(state_dir, FILE), dict(found)
    with files.locked(where):
        kept = files.read_json(where)
        for clash, words in now.items():
            if clash not in kept:
                host.report(SOURCE, "warning", words, fix_hint=HINT, state_dir=state_dir,
                            repo=clash.split()[1].rpartition("#")[0], recovers=True, group=clash)
        for clash in kept:
            if clash.startswith(kinds) and clash not in now:
                host.recovered(SOURCE, "", state_dir=state_dir, group=clash)
        still = {clash: words for clash, words in kept.items() if clash in now or not clash.startswith(kinds)}
        after = {**still, **now}
        if after != kept:
            files.write_json(where, after)


def check(host, config):
    """After each check: the hands' clashes reported, the gone ones cleared. Never raises."""
    try:
        facts = {"hands": handed.open_all(config["state_dir"])}
        facts["sessions"], facts["branches"] = _sessions(config, facts["hands"]), _branches(config, facts["hands"])
        report_new(host, config["state_dir"], [clash for _, rule in HAND_RULES for clash in rule(facts)],
                   tuple(f"{prefix} " for prefix, _ in HAND_RULES))
    except Exception as failure:                       # a broken file: the next check tries again
        log.log_action(config["state_dir"], f"owner clashes: the hands' check broke: {log.one_line(failure)}",
                       name=statemachine.LOG)


def card_clashes(config, repo_name, number, fixer, thread, fixers):
    """The clashes of a PR's card just built: `fixer` is who it says must act (mine.ready_owners), `thread` its
    thread card (its "tell" shows open work), `fixers` fix_sessions(). Never raises."""
    key = f"{repo_name}#{int(number)}"
    try:
        facts = {"key": key, "fixer": fixer, "fixers": fixers, "tell": (thread or {}).get("tell") or {}}
        return [clash for _, rule in CARD_RULES for clash in rule(facts)]
    except Exception as failure:
        log.log_action(config["state_dir"], f"owner clashes: the card's check of {key} broke: "
                                            f"{log.one_line(failure)}", name=statemachine.LOG)
        return []


def report_cards(host, config, clashes, repo_names):
    """After the cards of `repo_names` are built: their clashes ([(id, words)] from card_clashes()) reported once; one of
    a PR no longer on a card there (merged, closed) works again. Never raises."""
    try:
        report_new(host, config["state_dir"], clashes,
                   tuple(f"{prefix} {name}#" for prefix, _ in CARD_RULES for name in repo_names))
    except Exception as failure:
        log.log_action(config["state_dir"], f"owner clashes: the cards' check broke: {log.one_line(failure)}",
                       name=statemachine.LOG)


def register(host):
    """After each check, the hands' rules."""
    host.on("check", lambda config, state_dir, at: check(host, config))
