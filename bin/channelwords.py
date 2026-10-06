#!/usr/bin/python3
"""What pr-watch writes about the findings of a private review into its PR's channel (bin/channel.py): each by its
id, in the words of Copy as prompt (what is wrong and a suggested fix, never a step). The id lets the other side
answer one finding, and pr-watch see the answer (bin/channelsend.py). The PR's own Auto-fix (bin/autofix.py) says
what the session that fixes does with them (skills/open-channel), and whether pr-watch tells it by itself
(bin/devtell.py): the hook's line (bin/channelhint.py) and pr-watch's messages to it say it."""

AUTO_FIX = {False: "auto-fix off: ask before changing anything",
            True: "auto-fix on: fix, test, stage; never commit or push"}
ASK = {False: "Auto-fix is off: list these findings to your user, one line each, and change nothing until they say.",
       True: "Auto-fix is on: fix each finding in this checkout, run the repo's tests, stage what you changed (git add) "
             "and say so in the channel with the staged diff (git diff --cached); never commit, never push."}


def auto_fix(config):
    """auto_fix.on: off unless turned on. Off, pr-watch tells your sessions nothing by itself."""
    return (config.get("auto_fix") or {}).get("on") is True


def open_findings(review):
    """The findings of a private review that no mark settled."""
    return [item for item in (review or {}).get("findings") or [] if isinstance(item, dict) and not item.get("mark")]


def finding_text(finding):
    """One finding as Copy as prompt gives it (the page's promptOf()), its fix in a code block: what is wrong and a
    suggested fix, never a step (no fix, test, commit or push line)."""
    where = finding.get("where")
    place = f"The PR {where}" if where else (str(finding.get("file") or "The PR")
                                             + (f":{finding['line']}" if finding.get("line") else ""))
    text = f"{place}\n{str(finding.get('problem') or '').rstrip()}"
    fix = str(finding.get("fix") or "").rstrip()
    return text + (f"\n\nSuggested fix:\n```\n{fix}\n```" if fix.strip() else "")


def by_id(findings):
    """Findings each by its id, in the words of Copy as prompt: "f1 · src/app.py:3 …"."""
    return "\n\n".join((f"{item['id']} · " if item.get("id") else "") + finding_text(item) for item in findings)


def as_text(messages):
    """Channel messages ([(from, to, what, body)], bin/channelfile.py) as the file has them, for a session that does
    not read the file: pr-watch types or sends them (bin/channelcarry.py, bin/devtell.py)."""
    return "\n\n".join(f"### {who} → {to}: {what}" + (f"\n{body}" if body else "") for who, to, what, body in messages)


def findings_text(findings):
    """A channel's first message: Copy all as prompt's heading, then the findings by id."""
    return ("Review finding" if len(findings) == 1 else f"Review findings ({len(findings)})") + "\n\n" + by_id(findings)
