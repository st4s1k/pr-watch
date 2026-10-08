#!/usr/bin/python3
"""What pr-watch writes about the findings of a private review to the Claude session on your PR's branch
(bin/devtell.py): each by its id, in the words of Copy as prompt (what is wrong and a suggested fix, never a step).
The id lets your session answer one finding (bin/threadreply.py), and the card show the answer under it. The PR's own
Auto-fix (bin/autofix.py) says what that session does with them, and whether pr-watch tells it by itself."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fixpush import api as fixpush  # noqa: E402

# how a fix ends: staged for your user's push, or (the PR's Auto-push on) pushed by your session once all is settled;
# either way into the PR's one commit
ENDS = {False: "leave the push to your user. " + fixpush.ONE_COMMIT,
        True: "do not commit or push yet: once every finding is settled, pr-watch tells you to push them. "
              + fixpush.ONE_COMMIT}
ASK = {False: "Auto-fix is off: list these findings to your user, one line each, and change nothing until they say.",
       True: "Auto-fix is on: for each finding, take the review's fix, or answer with a better one or with evidence "
             "(read the code, run the tests, read the ticket and the reference repos first if you need to); the better "
             "fix wins, whoever proposed it, and each answer must bring something new: 3 rounds with no agreement go "
             "to your user. Taking a fix is agreeing: build it in this checkout, run the repo's tests, stage what you "
             "changed (git add) and say so to the review with the staged diff (git diff --cached); "}


def ask(auto, push=False):
    """What your session does with the findings: Auto-fix off, list them; on, settle and stage each, and either leave
    the push to your user or (push: the PR's Auto-push on) push once with pr-watch's command."""
    return ASK[True] + ENDS[push] if auto else ASK[False]


def auto_fix(config):
    """auto_fix.on: off unless turned on. Off, pr-watch tells your sessions nothing by itself."""
    return (config.get("auto_fix") or {}).get("on") is True


def open_findings(review):
    """The findings of a private review that no mark settled."""
    return [item for item in (review or {}).get("findings") or [] if isinstance(item, dict) and not item.get("mark")]


def finding_text(finding):
    """One finding as Copy as prompt gives it (the page's promptOf()), its fix in a code block: what is wrong and a
    suggested fix (and the review's fallback beside it, with what it leaves open: bin/settle/bestfix.py), never a step
    (no fix, test, commit or push line)."""
    where = finding.get("where")
    place = f"The PR {where}" if where else (str(finding.get("file") or "The PR")
                                             + (f":{finding['line']}" if finding.get("line") else ""))
    text = f"{place}\n{str(finding.get('problem') or '').rstrip()}"
    fix, fallback = str(finding.get("fix") or "").rstrip(), str(finding.get("fallback") or "").rstrip()
    return text + (f"\n\nSuggested fix:\n```\n{fix}\n```" if fix.strip() else "") \
        + (f"\n\nFallback, which leaves open {finding.get('stays')}:\n```\n{fallback}\n```" if fallback.strip() else "")


def by_id(findings):
    """Findings each by its id, in the words of Copy as prompt: "f1 · src/app.py:3 …"."""
    return "\n\n".join((f"{item['id']} · " if item.get("id") else "") + finding_text(item) for item in findings)
