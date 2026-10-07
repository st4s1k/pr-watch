#!/usr/bin/env python3
"""Render a Jira issue-XML export as readable plain text.

Usage: jira-render.py <file.xml> [--comments] [--no-desc]
"""
import html
import re
import sys


def item_of(xml: str) -> str:
    m = re.search(r"<item>(.*?)</item>", xml, re.S)
    return m.group(1) if m else xml


def field(src: str, tag: str) -> str:
    m = re.search(rf"<{tag}(?:\s[^>]*)?>(.*?)</{tag}>", src, re.S)
    return m.group(1) if m else ""


def text(raw: str) -> str:
    s = re.sub(r"<!\[CDATA\[|\]\]>", "", raw)
    s = re.sub(r"(?i)<br\s*/?>", "\n", s)
    s = re.sub(r"(?i)</(p|div|h[1-6]|tr|blockquote)>", "\n", s)
    s = re.sub(r"(?i)<li>", "  - ", s)
    s = re.sub(r"(?i)</li>", "\n", s)
    s = re.sub(r"(?i)</t[dh]>", " | ", s)
    s = re.sub(r"<[^>]+>", "", s)
    s = html.unescape(s)
    s = re.sub(r"[ \t]+", " ", s)
    s = re.sub(r"\n[ \t]+", "\n", s)
    return re.sub(r"\n{3,}", "\n\n", s).strip()


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    flags = {a for a in sys.argv[1:] if a.startswith("--")}
    if not args:
        print(__doc__.strip(), file=sys.stderr)
        return 2

    xml = open(args[0], encoding="utf-8", errors="replace").read()
    it = item_of(xml)

    key = text(field(it, "key"))
    head = [
        key,
        text(field(it, "type")),
        text(field(it, "status")),
        text(field(it, "priority")),
    ]
    print(" | ".join(h for h in head if h))
    print("summary : " + text(field(it, "summary")))
    for label, tag in (("assignee", "assignee"), ("reporter", "reporter"),
                       ("parent", "parent"), ("created", "created"),
                       ("updated", "updated"), ("resolution", "resolution")):
        v = text(field(it, tag))
        if v and v.lower() != "unassigned":
            print(f"{label:8}: {v}")

    subs = re.findall(r"<subtask[^>]*>([^<]+)</subtask>", it)
    if subs:
        print("subtasks: " + ", ".join(subs))

    links = re.findall(r"<issuelink>.*?<issuekey[^>]*>([^<]+)</issuekey>", it, re.S)
    if links:
        print("links   : " + ", ".join(sorted(set(links))))

    if "--no-desc" not in flags:
        desc = text(field(it, "description"))
        print("\n" + "-" * 72)
        if desc:
            print(desc)
        else:
            print("(The export has an empty description, a known export problem. Read the comments below,")
            print(" and ask for a new export before you quote the ticket.)")

    if "--comments" in flags or not text(field(it, "description")):
        body = re.findall(r'<comment[^>]*author="([^"]*)"[^>]*created="([^"]*)"[^>]*>(.*?)</comment>',
                          it, re.S)
        if body:
            print("\n" + "=" * 72)
            print(f"COMMENTS ({len(body)})")
            for author, created, c in body:
                print("\n--- " + html.unescape(author) + " · " + html.unescape(created))
                print(text(c))
    return 0


if __name__ == "__main__":
    sys.exit(main())
