"""A story of yours that nobody has worked on gets its open subtasks with no assignee sorted at once, after each read of
Jira (bin/ticketread.py), not at its Start (the maintainer, 2026-10-28: "if a ticket is on me, and it hasn't been
worked on, assign relevant subtask on me"). Untouched: no claim, session, WORK.md, PR or branch names the story or a
subtask, PR Watch never started on it, and no subtask is in progress. Each such subtask gets ONE answer from one
`claude -p` turn, kept in <state_dir>/tickets/triage.json: "you", "other" (who: devops, another team) or "unsure", and
the subtasks it needs first ("after": a tests subtask after the code it tests). Code acts on it: "you" is assigned to
you (one Jira write, its status left alone), "other" shows as "For <who>", "unsure" says so on its row; a subtask with an
assignee already gets no turn and no write. Your team's rules come from Your instructions, never from code. The file:
{"answers": {SUBTASK: {"for", "who", "after", "at", "why"?, "assigned"?}}, "asking": {STORY: when}}. The order
Start takes the subtasks in reads "after" (order.py)."""
from __future__ import annotations

import json
import os
import subprocess
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, commands, files, tools  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import extraprompt, family, fields, instructions, move, read, search, starts, who  # noqa: E402

FILE = "triage.json"
LIMIT = 180                                            # s: one sorting turn
ASKING = 300                                           # s: a turn still asking blocks a second one for the story
TOOLS = ("Read", "Glob", "Grep", "Skill")              # all the turn has; no safe mode: your skills must load
FOR = ("you", "other", "unsure")
SORTING = "Sorting · yours or someone else's"
UNSURE = "Unsure if yours: assign it in Jira if it is"
SOURCE, FAILED = "My tickets", "My tickets' sorting of a story's subtasks failed"
AGAIN = "My tickets sorts again at the next read of Jira."
ASK = ("You sort the subtasks of {story}, a story of the person you work for that nobody has worked on.\n\n"
       "Story: {title}\n{description}\n\nSubtasks to sort:\n{due}\n\nAll its subtasks, for \"after\":\n{siblings}\n\n"
       "For each subtask to sort say whose work it is: \"you\" (the person you work for), \"other\" (someone else: "
       "name who in \"who\", such as devops or another team) or \"unsure\". Also say in \"after\" which of its "
       "subtasks it needs done first (a tests subtask after the code it tests); an empty list for none. Your team's "
       "rules for this come from the person's instructions below, never your own guess.\n\n{rules}\n\n"
       "Answer with JSON only: {{\"KEY\": {{\"for\": \"you|other|unsure\", \"who\": \"devops\", "
       "\"after\": [\"KEY\"]}}}}")


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def kept(state_dir: str) -> dict:
    """The answers and the stories being asked, {} before the first."""
    return files.read_json(path(state_dir))


def untouched(read_: dict, found: dict, state_dir: str, head: dict, subs: list) -> bool:
    """True when story `head`, with its subtasks `subs`, is yours and nobody has worked on it."""
    key = head["key"]
    if family.whose(read_, head) or search.done(head):
        return False
    if any(starts.split(one)[0] == key for one in starts.every(state_dir)) or who.first(found, key):
        return False
    return not any(who.first(found, one["key"], key) or one.get("category") == search.PROGRESS for one in subs)


def due(read_: dict, found: dict, state_dir: str) -> dict:
    """{story: its subtask rows to sort}: the open subtasks with no assignee and no answer of the untouched stories."""
    answered = kept(state_dir).get("answers") or {}
    shown = {}
    for head, yours, theirs in family.units(read_):
        left = [one for one in theirs if not search.done(one) and not one.get("assignee") and one["key"] not in answered]
        if left and untouched(read_, found, state_dir, head, [*yours, *theirs]):
            shown[head["key"]] = left
    return shown


def prompt(head: dict, subs: list, siblings: list, rules: str) -> str:
    """The turn's words: the story, the subtasks to sort with their text, every subtask's key and title, `rules`."""
    return ASK.format(story=head["key"], title=head.get("title") or "", description=head.get("description") or "",
                      due="\n".join(f"- {one['key']}: {one.get('title') or ''}\n  {one.get('description') or ''}"
                                    for one in subs),
                      siblings="\n".join(f"- {one['key']}: {one.get('title') or ''}" for one in siblings),
                      rules=rules)


def parsed(text: str, keys: list, siblings: list) -> dict:
    """{key: {"for", "who", "after"}} of the JSON in `text`: a key missing, a bad "for" or text that does not read is
    "unsure" with its "why"; "after" keeps the other subtasks' keys only."""
    try:
        said = json.loads(text[text.index("{"):text.rindex("}") + 1])
    except ValueError:
        said = None
    said = said if isinstance(said, dict) else {}
    found = {}
    for key in keys:
        one = said.get(key)
        if not isinstance(one, dict) or one.get("for") not in FOR:
            found[key] = {"for": "unsure", "who": "", "after": [], "why": "the answer did not say"}
            continue
        after = one["after"] if isinstance(one.get("after"), list) else []
        found[key] = {"for": one["for"], "who": str(one.get("who") or "").strip()[:40],
                      "after": [other for other in dict.fromkeys(after) if other in siblings and other != key]}
    return found


def run(text: str, folder: str, flags: list) -> str:
    """One `claude -p` turn in `folder` (the state folder) with `text`, the model's `flags`; its output, "" when it
    did not run or failed."""
    claude = tools.find("claude")
    if not claude:
        return ""
    done = commands.outside([claude, "-p", text, "--name", "PR Watch · sorting subtasks", "--tools", ",".join(TOOLS),
                             "--allowedTools", *TOOLS, "--permission-mode", "dontAsk", "--strict-mcp-config", *flags],
                            timeout=LIMIT, cwd=folder, stdin=subprocess.DEVNULL)
    return done.stdout if done.returncode == 0 else ""


def change(state_dir: str, edit) -> bool:
    """`edit(data)` on the kept file under its lock, then written; what edit() gives."""
    with files.locked(path(state_dir)):
        data = kept(state_dir)
        result = edit(data)
        files.write_json(path(state_dir), data)
        return result


def claim(state_dir: str, story: str, now: datetime, keys: list) -> bool:
    """True when this process asks for `story`'s subtasks `keys`: none answered meanwhile, and no other turn on the
    story is still within ASKING s."""
    def mark(data: dict) -> bool:
        asking = data.setdefault("asking", {})
        if all(key in (data.get("answers") or {}) for key in keys):
            return False
        age = clock.since(asking.get(story), now)
        if age is not None and age < ASKING:
            return False
        asking[story] = now.strftime(clock.STAMP)
        return True
    return change(state_dir, mark)


def keep(state_dir: str, story: str, answers: dict, at: str) -> None:
    """The answers of a turn kept, its claim dropped."""
    def put(data: dict) -> None:
        kept_ = data.setdefault("answers", {})
        kept_.update({key: dict(one, at=at) for key, one in answers.items() if key not in kept_})
        data.setdefault("asking", {}).pop(story, None)
    change(state_dir, put)


def said(key: str, one: dict) -> str:
    """"ABC-11 for you", "ABC-12 for devops", "ABC-13 unsure"."""
    return f"{key} " + {"you": "for you", "other": f"for {one.get('who') or 'someone else'}"}.get(one["for"], "unsure")


def rules(state_dir: str) -> str:
    """Your instructions for every repo, as the turn reads them: a file's or a text's words; a skill is named, for the
    turn to open with the Skill tool (it is not loaded for it). Raises extraprompt.Gone for one that is gone."""
    parts = []
    for item in extraprompt.chosen(instructions.items(state_dir), ""):
        why = instructions.gone(state_dir, item)
        if why:
            raise extraprompt.Gone(why)
        parts.append(f"- Open the skill {item['value']} with the Skill tool: its rules apply."
                     if item["kind"] == "skill" else extraprompt.body(state_dir, item, ""))
    return "\n\n".join(parts)


def look(host: Host, state_dir: str, read_: dict, story: str, subs: list, flags: list, ask) -> None:
    """The one turn on `story`'s `subs`, its answers kept and logged; nothing kept when it gave no text."""
    head, yours, theirs = next(one for one in family.units(read_) if one[0]["key"] == story)
    siblings = [*yours, *theirs]
    text = ask(prompt(head, subs, siblings, rules(state_dir)), state_dir, flags)
    if not text:
        raise RuntimeError(f"{story}: the sorting turn gave no answer; it is asked again later")
    answers = parsed(text, [one["key"] for one in subs], [one["key"] for one in siblings])
    keep(state_dir, story, answers, host.clock().strftime(clock.STAMP))
    host.log(state_dir, f"{story}: sorted its subtasks: " + ", ".join(said(key, one) for key, one in answers.items()))


def assign(host: Host, site: str, state_dir: str, read_: dict, found: dict) -> None:
    """Each "you" answer not assigned yet, of a story still untouched: assigned to you when Jira says nobody has it
    (one PUT), and kept as assigned either way. A call that fails keeps nothing: the next read tries again."""
    answers = kept(state_dir).get("answers") or {}
    for head, yours, theirs in family.units(read_):
        todo = [one["key"] for one in theirs if (answers.get(one["key"]) or {}).get("for") == "you"
                and not answers[one["key"]].get("assigned")]
        if not todo or not untouched(read_, found, state_dir, head, [*yours, *theirs]):
            continue
        me = host.jira.call(site, search.ME).get("accountId")
        for key in todo:
            ticket = move.issue(key)
            if not (host.jira.call(site, f"{ticket}?fields=assignee").get("fields") or {}).get("assignee"):
                host.jira.call(site, f"{ticket}/assignee", {"accountId": me}, method="PUT")
            change(state_dir, lambda data, key=key: data["answers"][key].update(assigned=host.clock().strftime(clock.STAMP)))


def failed(host: Host, state_dir: str, failure: Exception) -> None:
    """A failure of the sorting, to the Errors panel until it works."""
    host.report(SOURCE, "warning", f"{FAILED}: {str(failure)[:200]}", fix_hint=AGAIN, state_dir=state_dir, recovers=True)


def sort(host: Host, config: dict, state_dir: str, on, flags: list, waits: dict | None, ask=run) -> None:
    """After a read of Jira: each untouched story's subtasks to sort get their one turn (none while a limit of the
    Usage tab holds, `waits`), then each "you" is assigned, by who is on the tickets then. on(config): who is on each
    ticket (who.facts()). Never raises: a failure goes to the Errors panel until it works; one story's does not stop
    the others."""
    site = read.site_of(config)
    if not read.signed(host, config) or read.kept(state_dir).get("site") != site:
        return
    broke = []
    try:
        read_ = read.kept(state_dir)
        for story, subs in ({} if waits else due(read_, who.facts(state_dir, on(config)), state_dir)).items():
            try:
                if claim(state_dir, story, host.clock(), [one["key"] for one in subs]):
                    look(host, state_dir, read_, story, subs, flags, ask)
            except Exception as failure:                  # the turn failed, a rules file is gone
                broke.append(failure)
        assign(host, site, state_dir, read_, who.facts(state_dir, on(config)))
    except Exception as failure:                          # Jira down, a full disk
        broke.append(failure)
    if broke:
        failed(host, state_dir, broke[0])
    else:
        host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)


def words(state_dir: str, read_: dict, found: dict) -> dict:
    """{subtask: its row's words}: SORTING for those waiting for their turn, "For <who>" for another's, UNSURE."""
    answers, shown = kept(state_dir).get("answers") or {}, {}
    for _, _, theirs in family.units(read_):
        for one in theirs:
            answer = answers.get(one["key"]) or {}
            if answer.get("for") == "other" and not one.get("assignee"):
                shown[one["key"]] = f"For {answer.get('who') or 'someone else'}"
            elif answer.get("for") == "unsure" and not one.get("assignee"):
                shown[one["key"]] = UNSURE
    for left in due(read_, found, state_dir).values():
        shown.update(dict.fromkeys((one["key"] for one in left), SORTING))
    return shown


def after(state_dir: str) -> dict:
    """{subtask: the subtasks it needs first} of the kept answers, for order.ordered()."""
    return {key: set(one.get("after") or []) for key, one in (kept(state_dir).get("answers") or {}).items()}
