"""Each finding's debate between the review and your session, <state_dir>/settle.json: where it stands, how many
rounds it took, the fix both agreed on, and both positions when it goes to you.

    {"<repo>#<PR>": {"<finding id>": {"state", "round", "fix", "why", "review", "session",
                                      "said": {"review": [...], "session": [...]}, "by", "at"}}}

state: DEBATING (a round with no agreement), AGREED (a fix both take, "fix" in a few words: your session builds it;
a snippet that replaces the review's goes into the finding itself: bin/settlefinding.py), NOT_A_PROBLEM or LEFT
(said by the review's command, which marks the finding too), YOUR_CALL (ROUNDS rounds, or a position repeated:
"review" and "session" are the two positions, "why" says which; only the card settles it then). said: each side's
earlier positions, as compared; by: "review", or "you" for a pick on the card (final: the review's verdicts refuse
it). A finding's debate lasts while the finding does: a new review keeps only those of its earlier findings still
open or settled (keep())."""
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.clock import STAMP  # noqa: E402
from settle import findstates  # noqa: E402
from thread.api import key_of  # noqa: E402

FILE = "settle.json"                                   # in the state folder
DEBATING, AGREED, NOT_A_PROBLEM, LEFT, YOUR_CALL = "debating", "agreed", "not a problem", "left as is", "your call"
ROUND, REPEATED = "round", "repeated"                  # the review's verdicts with no agreement
LOCALLY = "fixed locally"                              # bin/selfreview.py's mark: the review read it in your checkout
ROUNDS = 3                                             # rounds without agreement before it goes to you
SIDES = ("review", "session")
VERDICTS = {                                           # what the review's command takes, by verdict
    AGREED: ("the fix in a few words",),
    NOT_A_PROBLEM: ("why it is not a problem",),
    LEFT: ("what stays open",),
    ROUND: ("your position", "its position"),
    REPEATED: ("your position", "its position"),
}
LIMIT = 300                                            # a position or a why, in characters


def path(state_dir):
    return os.path.join(state_dir, FILE)


def read(state_dir):
    """{"<repo>#<PR>": {finding id: its debate}}; {} when there is none, or the file does not read."""
    return files.read_tables(path(state_dir))


def of(state_dir, repo_name, number):
    """{finding id: its debate} of one PR."""
    return {key: value for key, value in (read(state_dir).get(key_of(repo_name, number)) or {}).items()
            if isinstance(value, dict)}


def change(state_dir, repo_name, number, finding, update):
    """update(entry) changes one finding's debate in place under the file's lock and returns (ok, message); the file is
    written only when it said ok."""
    with files.locked(path(state_dir)):
        data, key = read(state_dir), key_of(repo_name, number)
        entry = dict((data.get(key) or {}).get(finding) or {})
        ok, message = update(entry)
        if ok:
            data.setdefault(key, {})[finding] = entry
            files.write_json(path(state_dir), data)
    if ok:                                             # its state, as one line of the state log
        findstates.log(state_dir, repo_name, number, finding, entry["state"], "you" if entry.get("by") == "you" else
                       findstates.SESSION, message)
    return ok, message


def reviewed(state_dir, repo_name, number, before, after):
    """A new review of the PR recorded (its findings `after`, the record's `before`): the debates of the findings it
    still has stay; one fixed, new, or fixed locally and found again starts with none, so an id used again never
    inherits a debate."""
    marks = {item.get("id"): item.get("mark") for item in before or [] if isinstance(item, dict)}
    keep(state_dir, repo_name, number, [item.get("id") for item in after or [] if isinstance(item, dict)
                                        and item.get("id") in marks
                                        and not (marks[item.get("id")] == LOCALLY and not item.get("mark"))])


def keep(state_dir, repo_name, number, ids):
    """Only the debates of these findings of the PR stay."""
    with files.locked(path(state_dir)):
        data, key = read(state_dir), key_of(repo_name, number)
        before = data.get(key) or {}
        kept = {one: entry for one, entry in before.items() if one in set(ids)}
        if kept != before:
            data[key] = kept
            files.write_json(path(state_dir), {name: value for name, value in data.items() if value})


def one_line(text):
    return " ".join(str(text or "").split())[:LIMIT]


def plain(text):
    """A position as compared: its words, lower case, nothing else (a repeat in other spacing is a repeat)."""
    return " ".join(re.findall(r"\w+", str(text or "").lower()))


def record(state_dir, repo_name, number, finding, verdict, texts, at):
    """The review's verdict on your session's answer about one finding (VERDICTS); returns (ok, message). A finding
    gone to you, or picked by you, takes no verdict: the person settled it on the card."""
    wants = VERDICTS.get(verdict)
    if not wants:
        return False, f"not a verdict: {verdict!r} ({', '.join(VERDICTS)})"
    texts = [one_line(text) for text in texts]
    if len(texts) != len(wants) or not all(texts):
        return False, f"{verdict} takes {' and '.join(wants)}"

    def update(entry):
        if entry.get("state") == YOUR_CALL:
            return False, f"{finding} went to the person ({entry.get('why')}): they pick on the card"
        if entry.get("by") == "you":
            return False, f"{finding}: the person picked its fix on the card: final"
        if verdict in (ROUND, REPEATED):
            said = {side: list((entry.get("said") or {}).get(side) or []) for side in SIDES}
            again = verdict == REPEATED or any(plain(text) in said[side] for side, text in zip(SIDES, texts))
            rounds = int(entry.get("round") or 0) + 1
            entry.update(round=rounds, review=texts[0], session=texts[1],
                         said={side: said[side] + [plain(text)] for side, text in zip(SIDES, texts)})
            entry["state"] = YOUR_CALL if again or rounds >= ROUNDS else DEBATING
            entry.pop("why", None)
            if entry["state"] == YOUR_CALL:
                entry["why"] = "a position repeated" if again else f"{rounds} rounds without agreement"
        else:
            entry["state"] = verdict
            for field in ("fix", "why"):
                entry.pop(field, None)
            entry["fix" if verdict == AGREED else "why"] = texts[0]
        entry.update(by="review", at=at.strftime(STAMP))
        return True, said_of(finding, entry)
    return change(state_dir, repo_name, number, finding, update)


def pick(state_dir, repo_name, number, finding, side, at):
    """Your pick on the card for a finding gone to you: that side's position is the agreed fix, your session builds
    it. Returns (ok, message)."""
    if side not in SIDES:
        return False, f"pick the review's or your session's: not {side!r}"

    def update(entry):
        if entry.get("state") != YOUR_CALL:
            return False, f"{finding} is not waiting for your call"
        entry.update(state=AGREED, fix=entry.get(side) or "", by="you", at=at.strftime(STAMP))
        return True, said_of(finding, entry)
    return change(state_dir, repo_name, number, finding, update)


def said_of(finding, entry):
    """What the command prints: "f2: debating · round 2", "f2: your call (3 rounds without agreement)"."""
    state = entry.get("state")
    detail = {DEBATING: f" · round {entry.get('round')}", AGREED: f": {entry.get('fix')}",
              YOUR_CALL: f" ({entry.get('why')})"}.get(state, f": {entry.get('why')}")
    return f"{finding}: {state}{detail}"


def known(state_dir):
    """The PRs with a debate, or a finding still open in the state log."""
    return set(read(state_dir)) | findstates.open_prs(state_dir)


def drop(state_dir, keys):
    """The debates of these PRs ("<repo>#<PR>": merged or closed) go, and their findings still open end in the state
    log. Returns the keys dropped."""
    findstates.ended(state_dir, keys)
    return files.drop_keys(path(state_dir), keys)
