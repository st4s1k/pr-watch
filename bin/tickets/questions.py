"""Questions for others: what a session on a ticket needs someone else to decide (an architect, a product owner), kept in
parts, never as prose, for My tickets' list at its top (dashboard/ui/questions/). The session asks with
`pr-watch-ctl.sh question` (bin/ticketctl.py); you copy it as text or for Jira, paste their answer back with the link
to where it was decided, and its session is told; it then says what it read (`pr-watch-ctl.sh decided`). Only a
question that blocks stops its ticket (blocking(): the row's "Waits for a decision", My PRs' point 5); one that blocks
nothing is built as the ticket says meanwhile.

Kept: <ticket folder>/questions.json, {"questions": [{id "q1"…, key, role, blocks ("" for none), by ("session",
"fix", "review"), repo, pr, at, parts: {title, why, case, rules [{name, link, says}], today, choices [..], pick,
pickWhy, checked}, answer: {text, link, at}, read: {said, at}}]}.
Why: the maintainer, 2026-10-13: "there may be discrepancies found, inconsistencies, or missed stuff, clarifications
for implementation, those allow the flow to stop and need a place to easily view them and copy them for people who
make the architectural or design decisions to decide"."""
from __future__ import annotations

import html
import importlib.util
import os
import re
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import answer as answers, door, keys, read as jiraread, start, starts, work  # noqa: E402

FILE = "questions.json"                                # in the ticket's folder
BY = ("session", "fix", "review")                      # who asked: the ticket's session, a PR's fix session, the review
TEXTS = ("title", "why", "case", "today", "pickWhy", "checked")   # the parts that are plain text, in the copies' order
LIMIT = 25                                             # words of a sentence, writing-std's
LONGEST = 1500                                         # characters of one part
LINK = re.compile(r"https?://\S+")
NO_LINK = "Add the link to where it was decided: a decision is cited by its link"
ELSE = "Something else"                                # the copies' last choice
DEVSTARTS = "devstarts.json"                           # in the state folder: the PRs' fix sessions (bin/devstart.py)
ANSWER = ("PR Watch: your question for the {role} has its answer {mark}.\nYour question ({id}): {title}\nWhere it was "
          "decided: {link}\n{said}\nRun `pr-watch-ctl.sh decided {key} {id} \"<what you read, one line>\"`, then put the "
          "decision with its link in plan.md, the PR description and the story's status comment.")
INLINE = "Their answer: {text}"
LONG = "Their answer is long, so it is in {path}: read all of it."


def _checker():
    """writing-std's check.py (sentences(), long_sentences()), as it ships beside bin/; None when not there."""
    path = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "skills",
                        "writing-std", "check.py")
    spec = importlib.util.spec_from_file_location("writingcheck", path)
    if not spec or not spec.loader or not os.path.isfile(path):
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CHECK = _checker()


def _plain(part: str, text: object) -> str:
    """One part's text, its spaces folded; ValueError naming the part when it is empty, too long or has a sentence
    over LIMIT words."""
    text = " ".join(str(text or "").split())
    if not text or len(text) > LONGEST:
        raise ValueError(f"{part}: 1 to {LONGEST} characters")
    found = CHECK.sentences(text) if CHECK else [(1, sentence.split()) for sentence in re.split(r"[.!?]\s", text)]
    long = CHECK.long_sentences(found, LIMIT) if CHECK else [one for one in found if len(one[1]) > LIMIT]
    if long:
        words = long[0][1]
        raise ValueError(f"{part}: a sentence of {len(words)} words, {LIMIT} at most: {' '.join(words[:8])} …")
    return text


def parts_checked(parts: dict) -> dict:
    """The question's parts as kept; ValueError with the first part that is missing or breaks a rule: each text
    plain and short, at least one rule each with its http(s) link, at least two choices, a pick among them."""
    if not isinstance(parts, dict):
        raise ValueError("the question is an object of parts")
    kept: dict = {part: _plain(part, parts.get(part)) for part in TEXTS}
    rules = parts.get("rules")
    rules = rules if isinstance(rules, list) else []
    if not rules:
        raise ValueError("rules: at least one rule, with its link")
    kept["rules"] = []
    for number, rule in enumerate(rules, 1):
        rule = rule if isinstance(rule, dict) else {}
        link = str(rule.get("link") or "").strip()
        if not LINK.fullmatch(link):
            raise ValueError(f"rule {number}: its link, http or https, pinned to what you read")
        kept["rules"].append({"name": _plain(f"rule {number} name", rule.get("name")), "link": link,
                              "says": _plain(f"rule {number} says", rule.get("says"))})
    choices = parts.get("choices")
    choices = choices if isinstance(choices, list) else []
    if len(choices) < 2:
        raise ValueError("choices: at least two, each on its own")
    kept["choices"] = [_plain(f"choice {letter(number)}", choice) for number, choice in enumerate(choices)]
    pick = str(parts.get("pick") or "").strip().lower()
    if pick not in [letter(number) for number in range(len(choices))]:
        raise ValueError(f"pick: the letter of one choice, a to {letter(len(choices) - 1)}")
    kept["pick"] = pick
    return kept


def letter(number: int) -> str:
    return "abcdefghijklmnopqrstuvwxyz"[number]


def path(state_dir: str, key: str) -> str:
    return os.path.join(work.folder(state_dir, key), FILE)


def kept(state_dir: str, key: str) -> list:
    return [one for one in files.read_json(path(state_dir, key)).get("questions") or [] if isinstance(one, dict)]


def ask(state_dir: str, key: str, role: str, blocks: str, parts: dict, at: datetime, by: str = "session",
        repo: str | None = None, pr: int | None = None) -> str:
    """A question for `role` on ticket `key`, kept: its id. blocks: what it stops, "" when nothing (built as the
    ticket says). ValueError for a key that is none, a role that is no short line, or parts that break a rule."""
    keys.checked(key)
    role = " ".join(str(role or "").split())
    if not role or len(role) > 60:
        raise ValueError("--for: who decides, in a few words")
    if by not in BY:
        raise ValueError(f"by: one of {', '.join(BY)}")
    blocks = blocked(blocks)
    question = {"key": key, "role": role, "blocks": blocks, "by": by, "at": at.strftime(clock.STAMP),
                "parts": parts_checked(parts), **({"repo": repo, "pr": int(pr)} if repo and pr else {})}
    with files.locked(path(state_dir, key)):
        found = kept(state_dir, key)
        question["id"] = f"q{max([int(one['id'][1:]) for one in found if str(one.get('id', ''))[1:].isdigit()] + [0]) + 1}"
        files.write_json(path(state_dir, key), {"questions": [*found, question]})
    return question["id"]


def asked(state_dir: str, key: str, role: str, blocks: str, parts: dict, at: datetime, by: str = "session",
          repo: str | None = None, pr: int | None = None) -> str:
    """The session asks (`pr-watch-ctl.sh question`): ask(), and one that blocks makes the ticket wait as an ask does
    (door.py). ValueError for parts that break a rule, Claimed for a ticket you claimed, states.Refused when the ticket
    is in no state it may ask in: nothing kept then."""
    parts_checked(parts)
    work.hold(state_dir, key)
    if blocked(blocks):
        door.said(state_dir, key, "ask")
    return ask(state_dir, key, role, blocks, parts, at, by, repo, pr)


def blocked(blocks: str) -> str:
    """What a question stops, "" for nothing ("none"); ValueError for a text that breaks a rule."""
    blocks = " ".join(str(blocks or "").split())
    return "" if blocks.lower() in ("", "none", "nothing") else _plain("blocks", blocks)


def blocking(state_dir: str, key: str) -> list:
    """The questions on ticket `key` that stop it: open (no answer yet) and with what they block."""
    try:
        return [one for one in kept(state_dir, key) if one.get("blocks") and not one.get("answer")]
    except ValueError:                                    # no Jira key: none
        return []


def listed(state_dir: str, now: datetime, site: str = "") -> list:
    """Every question of every ticket with a folder, newest first, as My tickets' list shows it: {key, id, kind
    ("blocks" while it blocks, else "built"), title, role, blocks, at, parts, copies, answer, read}."""
    rows = []
    for key in sorted(work.worked(state_dir)):
        for one in kept(state_dir, key):
            rows.append({"key": key, "id": one["id"], "kind": "blocks" if one.get("blocks") else "built",
                         "title": one["parts"]["title"], "role": one["role"], "blocks": one.get("blocks") or "",
                         "at": one.get("at"), "parts": one["parts"], "copies": copies(one, site),
                         "answer": one.get("answer"), "read": one.get("read")})
    return sorted(rows, key=lambda row: (row["at"] or "", row["id"]), reverse=True)


def _one(state_dir: str, key: str, id: str) -> dict:
    found = next((one for one in kept(state_dir, key) if one.get("id") == id), None)
    if not found:
        raise ValueError(f"{key} has no question {id}")
    return found


def _change(state_dir: str, key: str, id: str, change: dict) -> None:
    with files.locked(path(state_dir, key)):
        found = kept(state_dir, key)
        files.write_json(path(state_dir, key), {"questions": [
            {name: value for name, value in {**one, **change}.items() if value is not None}
            if one.get("id") == id else one for one in found]})


def answer(host: Host, state_dir: str, acts: start.Acts, key: str, id: str, text: str, link: str) -> tuple:
    """Send under a question: (200, {"ok": True}) once its session got `text` with `link`, kept as its answer (an
    answer again replaces it, what the session read goes); else (4xx, {"ok": False, "message": why})."""
    text, link = (text or "").strip(), (link or "").strip()
    if not text or len(text) > answers.LONGEST:
        return 400, start.no(f"An answer is 1 to {answers.LONGEST} characters")
    if not LINK.fullmatch(link):
        return 400, start.no(NO_LINK)
    try:
        question = _one(state_dir, key, id)
    except ValueError as wrong:
        return 404, start.no(str(wrong))
    record = session_of(state_dir, question)
    if not record:
        return 409, start.no(f"No session of PR Watch's is on {key} now: answer again once one runs")
    try:
        status, notice = acts.tell(start.config_of(host, state_dir), record, message(state_dir, question, text, link),
                                   once=answers.mark(key, question["parts"]["title"], text))
    except Exception as failure:                          # the messenger broke, or the file was not written
        status, notice = "failed", str(failure)[:160]
    if status not in start.TOLD:
        return 409, start.no(f"Its session did not get your answer: {notice}")
    _change(state_dir, key, id, {"answer": {"text": text, "link": link, "at": host.clock().strftime(clock.STAMP)},
                                 "read": None})
    host.log(state_dir, f"{key}: your answer to question {id} for the {question['role']} went to its session")
    return 200, {"ok": True}


def session_of(state_dir: str, question: dict) -> dict | None:
    """Whom an answer goes to: the PR's fix session while it runs, for one it asked; else PR Watch's session on the
    ticket or its story (the review's question goes there too)."""
    if question.get("by") == "fix":
        pr_key = f"{question.get('repo')}#{question.get('pr')}"
        for record in files.read_json(os.path.join(state_dir, DEVSTARTS)).values():
            if isinstance(record, dict) and record.get("pr") == pr_key and record.get("state") == "started" \
                    and record.get("session"):
                return record
    key = question["key"]
    _, record = starts.holding(state_dir, key, jiraread.story_of(state_dir, key))
    return record if record and record.get("state") == "started" else None


def message(state_dir: str, question: dict, text: str, link: str) -> str:
    """The message to its session: the answer in it, or one longer than answers.INLINE written to the ticket's
    folder and named."""
    key = question["key"]
    if len(text) <= answers.INLINE:
        said = INLINE.format(text=text)
    else:
        where = os.path.join(work.folder(state_dir, key), f"answer-{question['id']}.md")
        files.write_text(where, text)
        said = LONG.format(path=where)
    return ANSWER.format(role=question["role"], mark=answers.mark(key, question["parts"]["title"], text),
                         id=question["id"], title=question["parts"]["title"], link=link, said=said, key=key)


def read(state_dir: str, key: str, id: str, said: str, at: datetime) -> dict:
    """The session says what it read of the answer (`pr-watch-ctl.sh decided`): shown under the question as
    "Decided: …". ValueError for a question that is none, has no answer yet, or a said that is no line."""
    said = " ".join(str(said or "").split())
    if not said or len(said) > work.LONGEST:
        raise ValueError(f"what it read: one line of 1 to {work.LONGEST} characters")
    if not _one(state_dir, key, id).get("answer"):
        raise ValueError(f"{id} on {key} has no answer yet")
    _change(state_dir, key, id, {"read": {"said": said, "at": at.strftime(clock.STAMP)}})
    return _one(state_dir, key, id)


def copies(question: dict, site: str = "") -> dict:
    """{"text": {html, plain}, "jira": {html, plain}}: the question to paste where its decider reads, in its parts'
    order, each choice on its own line. Jira's plain is its wiki markup."""
    parts, key = question["parts"], question["key"]
    choices = [*(f"{letter(n)}) {choice}" for n, choice in enumerate(parts["choices"])),
               f"{letter(len(parts['choices']))}) {ELSE}"]
    url = f"{site.rstrip('/')}/browse/{key}" if site else ""
    esc = html.escape
    text_plain = "\n".join([f"{key}: {parts['title']}", parts["why"], parts["case"],
                            *(f"- {rule['name']} ({rule['link']}): {rule['says']}" for rule in parts["rules"]),
                            f"Today: {parts['today']}", "", "Which one?", *choices, "",
                            f"My pick is {parts['pick']}, {parts['pickWhy']}"])
    text_html = "".join([f"<b>{esc(key)}: {esc(parts['title'])}</b><br>", f"{esc(parts['why'])}<br>",
                         f"{esc(parts['case'])}<br><ul>",
                         *(f'<li><a href="{esc(rule["link"])}">{esc(rule["name"])}</a>: {esc(rule["says"])}</li>'
                           for rule in parts["rules"]),
                         f"</ul>Today: {esc(parts['today'])}<br><br>Which one?<br>",
                         *(f"{esc(choice)}<br>" for choice in choices),
                         f"<br>My pick is {esc(parts['pick'])}, {esc(parts['pickWhy'])}"])
    waits = question.get("blocks") or "Nothing: built as the ticket says."
    pick = f"{parts['pick']}, {parts['pickWhy']}"
    sections = [("The case", [parts["case"]]), ("What the rules say", None), ("What the code does today", [parts["today"]]),
                ("The choices", choices), ("Our pick", [pick]), ("Waits on this", [waits]),
                ("Already checked", [parts["checked"]])]
    head = f"Question for the {question['role']}: {parts['title']}"
    jira_plain = [f"*{head}* ({f'[{key}|{url}]' if url else key})", parts["why"]]
    jira_html = [f"<b>{esc(head)}</b> ({f'<a href={chr(34)}{esc(url)}{chr(34)}>{esc(key)}</a>' if url else esc(key)})"
                 f"<br>{esc(parts['why'])}<br>"]
    for name, lines in sections:
        jira_plain += ["", f"*{name}*"]
        jira_html.append(f"<br><b>{esc(name)}</b><br>")
        if lines is None:
            jira_plain += [f"* [{rule['name']}|{rule['link']}]: {rule['says']}" for rule in parts["rules"]]
            jira_html.append("<ul>" + "".join(f'<li><a href="{esc(rule["link"])}">{esc(rule["name"])}</a>: '
                                              f'{esc(rule["says"])}</li>' for rule in parts["rules"]) + "</ul>")
        else:
            jira_plain += lines
            jira_html.append("".join(f"{esc(line)}<br>" for line in lines))
    return {"text": {"plain": text_plain, "html": text_html},
            "jira": {"plain": "\n".join(jira_plain), "html": "".join(jira_html)}}
