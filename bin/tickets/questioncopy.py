"""A question for others as its decider reads it (questions.py): the short form to paste anywhere ("text") and the whole
one for Jira ("jira", its plain text Jira's wiki markup), each as rich text and plain, in its parts' order, each
choice on its own line and "Something else" last. Why: the maintainer, 2026-10-13: "can it be more human looking,
better formatting? choices on each own line?"."""
from __future__ import annotations

import html

ELSE = "Something else"                                # the copies' last choice


def letter(number: int) -> str:
    return "abcdefghijklmnopqrstuvwxyz"[number]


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
