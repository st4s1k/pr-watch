#!/usr/bin/python3
"""What pr-watch writes about the findings of a private review into its PR's channel (bin/channel.py): each by its
id, in the words of Copy as prompt (what is wrong and a suggested fix, never a step). The id lets the other side
answer one finding, and pr-watch see the answer (bin/channelsend.py)."""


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


def findings_text(findings):
    """A channel's first message: Copy all as prompt's heading, then the findings by id."""
    return ("Review finding" if len(findings) == 1 else f"Review findings ({len(findings)})") + "\n\n" + by_id(findings)
