"""What the review checked: the questions a review asks, the broad search it makes and what it did not check, in
<status>.plan.json beside its status file. The session writes it with bin/review-plan.py (command()); the lock shows
it as one closed fold under the line and the stepper (checked_fold(), lockbody.py). Never a finding's text beyond the
one line that says what decided a question: it is the answer, not the comment. File: {"questions": [{"q", "source",
"ok": true|false|null, "answer", "link"}], "searched": {"files", "lines", "found", "earlier"}, "limits": [line]}."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, log  # noqa: E402
from reviews.steps import REVIEW_STEPS, plural  # noqa: E402

SUFFIX = ".plan.json"
Plan = Dict[str, Any]
USAGE = ("usage: review-plan.py ask <status-file> <source> <question>\n"
         "       review-plan.py answer <status-file> <n> yes|no <answer> [<comment link>]\n"
         "       review-plan.py searched <status-file> <files> <lines> <found> [<earlier comments, one line>]\n"
         "       review-plan.py limit <status-file> <what was not checked>")
HOW = {"Lock": "holds the merge while the review runs.",
       "Ticket": "reads the story and its acceptance criteria, and writes the questions this change must answer.",
       "Code": "reads every changed file at the PR head, and adds the questions the change itself raises.",
       "Find": "answers each question from the code, searches the rest for anything else, and tries to disprove every "
               "problem before saying it.",
       "Comments": "posts one comment per problem, on its line, with a fix.",
       "Verdict": "approves or asks for changes, says what it did not check, and takes the lock off."}   # by step name
SOURCES_USE = "decision records, contracts and library code wherever the change touches them; sibling services for house style."


def source_words(repo: Dict[str, Any]) -> str:
    """One reference repo as this pass's sync recorded it (refs.status()): "architecture at a1b2c3d", or
    "architecture: not fetched, <why> (reads a1b2c3d)" when the last fetch failed."""
    name, sha = plain(repo.get("name") or ""), (repo.get("sha") or "")[:7]
    if repo.get("error"):
        return f"{name}: not fetched, {plain(repo['error'])}" + (f" (reads {sha})" if sha else "")
    return f"{name} at {sha}" if sha else f"{name}: not fetched"


def sources_words(repos: Optional[Sequence[Dict[str, Any]]]) -> str:
    """The Ticket step's last sentence: the reference repos with the commits read, the sibling services."""
    if not repos:
        return "No reference repos set; reads sibling services for house style."
    return f"Reads the reference repos at their latest main ({', '.join(map(source_words, repos))}): {SOURCES_USE}"


def how(repos: Optional[Sequence[Dict[str, Any]]]) -> str:
    """The fold "How this review works": one numbered line per step of REVIEW_STEPS, the reference repos in Ticket's."""
    lines = [f"{number}. **{name}** \u00b7 {HOW[name]}" + (f" {sources_words(repos)}" if name == "Ticket" else "")
             for number, (name, _) in enumerate(REVIEW_STEPS, start=1)]
    return "\n".join(["<details><summary>How this review works</summary>\n", *lines, "\n</details>"])


def plain(text: Any) -> str:
    """A text that renders as written: one line, no HTML ("List<Order>", "</details>"), no mention of a GitHub user
    ("@Transactional"), no math ("$")."""
    return (log.one_line(text, 300).replace("<", "&lt;").replace(">", "&gt;").replace("@", "@\u2060")
            .replace("$", "&#36;"))


def load(status: str) -> Plan:
    """<status>.plan.json, {} without it or when it does not read."""
    return files.read_json(status + SUFFIX)


def save(status: str, plan: Plan) -> None:
    files.write_json(status + SUFFIX, plan)


def ask(status: str, source: str, question: str) -> int:
    """Add a question that is still open: its number, from 1."""
    plan = load(status)
    questions = plan.setdefault("questions", [])
    questions.append({"q": plain(question), "source": plain(source), "ok": None, "answer": "", "link": None})
    save(status, plan)
    return len(questions)


def answer(status: str, number: int, yes: bool, words: str, link: Optional[str] = None) -> None:
    """Answer question `number` as checked: yes or no, one line with what decided it, the comment's link on a no."""
    plan = load(status)
    questions = plan.get("questions") or []
    if not 1 <= number <= len(questions):
        raise ValueError(f"no question {number}")
    questions[number - 1].update(ok=yes, answer=plain(words), link=link or None)
    save(status, plan)


def searched(status: str, count: int, lines: int, found: int, earlier: str = "") -> None:
    """The broad search: `count` changed files and `lines` lines read for anything else, `found` new problems."""
    plan = load(status)
    plan["searched"] = {"files": count, "lines": lines, "found": found, "earlier": plain(earlier) if earlier else ""}
    save(status, plan)


def limit(status: str, words: str) -> None:
    """One thing the review did not check."""
    plan = load(status)
    plan.setdefault("limits", []).append(plain(words))
    save(status, plan)


def fold(summary: str, inner: str) -> str:
    """A fold with a blank line inside each side, so its markdown renders."""
    return f"<details><summary>{summary}</summary>\n\n{inner}\n\n</details>"


def question_block(item: Dict[str, Any], checking_now: bool) -> str:
    ok = item.get("ok")
    mark = "⏳" if ok is None else "✅" if ok else "❌"
    first = f"{mark} **{'Checking now: ' if checking_now else ''}{item.get('q', '')}** · {item.get('source', '')}"
    said = item.get("answer") or ""
    if ok is False and item.get("link"):
        said += f" [See the comment]({item['link']})."
    return first + (f"\n{said}" if said else "")


def questions_part(questions: List[Dict[str, Any]], running: bool) -> str:
    first_open = next((index for index, item in enumerate(questions) if item.get("ok") is None), None)
    blocks = [question_block(item, running and index == first_open) for index, item in enumerate(questions)]
    return "#### Checked on purpose\n\n" + "\n\n".join(blocks)


def search_part(search: Dict[str, Any]) -> str:
    found = search.get("found") or 0
    said = (f"Read all {plural(search.get('files') or 0, 'changed file')}, {plural(search.get('lines') or 0, 'line')}, "
            f"for anything else: ")
    line = (f"✅ {said}found nothing new." if not found
            else f"❌ {said}found {found}: see the comments.")
    return "#### Searched broadly\n\n" + line + (f"\n{search['earlier']}" if search.get("earlier") else "")


def checked_fold(plan: Plan, running: bool, sources: Optional[Sequence[Dict[str, Any]]] = None) -> str:
    """The fold "What the review checked" ("is checking" while it runs), "" when the plan has no question, no search
    and no limit. Closed; the nested "How this review works" last, its step 3 naming `sources` (refs.status())."""
    questions, search, limits = plan.get("questions") or [], plan.get("searched") or {}, plan.get("limits") or []
    if not (questions or search or limits):
        return ""
    if running:
        title = "<b>What the review is checking</b>" + (f" · {plural(len(questions), 'question')} so far"
                                                         if questions else "")
    else:
        parts = ([plural(len(questions), "question")] if questions else []) \
            + ([plural(search.get("files") or 0, "file")] if search else []) + (["its limits"] if limits else [])
        title = "<b>What the review checked</b> · " + ", ".join(parts)
    inner = [questions_part(questions, running)] if questions else []
    inner += [search_part(search)] if search else []
    inner += ["#### Not checked\n\n" + "\n".join(f"⚪ {line}" for line in limits)] if limits else []
    return fold(title, "\n\n".join(inner + [how(sources)]))


def command(argv: Sequence[str]) -> Tuple[int, str]:
    """review-plan.py's work: (exit code, the line it prints); 2 with the usage for arguments that do not fit."""
    verb, args = (argv[0] if argv else ""), list(argv[1:])
    try:
        if verb == "ask" and len(args) == 3:
            return 0, f"question {ask(*args)} asked"
        if verb == "answer" and len(args) in (4, 5) and args[2] in ("yes", "no"):
            answer(args[0], int(args[1]), args[2] == "yes", args[3], *args[4:])
            return 0, f"question {int(args[1])} answered"
        if verb == "searched" and len(args) in (4, 5) and not (len(args) == 5 and args[4].strip().isdigit()):
            searched(args[0], int(args[1]), int(args[2]), int(args[3]), *args[4:])
            return 0, "search noted"
        if verb == "limit" and len(args) == 2:
            limit(*args)
            return 0, "limit noted"
    except ValueError as error:
        return 2, f"{error}\n{USAGE}"
    return 2, USAGE
