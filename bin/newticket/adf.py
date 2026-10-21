"""The jira-ticket skill's own logic, loaded from the skill's folder as jira-create.py loads jira-comment.py, never copied:
markdown to ADF (jira-comment.py's to_adf, jira-create.py's unwrap), and which fields of a sibling ticket a new one takes
(jira-create.py's copy_fields and create_value). And ADF back to plain text, for a before and after."""
import importlib.util
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
SKILL = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "skills", "jira-ticket")


def _load(file):
    found = importlib.util.spec_from_file_location(file.replace("-", "_")[:-3], os.path.join(SKILL, file))
    module = importlib.util.module_from_spec(found)
    found.loader.exec_module(module)
    return module


_comment, _create = _load("jira-comment.py"), _load("jira-create.py")
to_adf, unwrap = _comment.to_adf, _create.unwrap
copy_fields, create_value = _create.copy_fields, _create.create_value


def markdown_to_adf(text):
    """The markdown body as an ADF document: soft-wrapped lines joined, as jira-create.py does."""
    return to_adf(unwrap(text))


def _inline(node):
    text = node.get("text", "")
    marks = {mark["type"] for mark in node.get("marks", [])}
    return f"`{text}`" if "code" in marks else f"**{text}**" if "strong" in marks else text


def _lines(node):
    """One block's plain-text lines: headings with #, list items with - or their number, a table row with |."""
    kind, content = node.get("type"), node.get("content") or []
    if kind == "text":
        return [_inline(node)]
    if kind == "hardBreak":
        return ["\n"]
    if kind == "codeBlock":
        return ["```\n" + "".join(one.get("text", "") for one in content) + "\n```"]
    inner = "".join(line for one in content for line in _lines(one)) if kind in ("paragraph", "heading", "tableHeader", "tableCell") else ""
    if kind == "heading":
        return ["#" * node.get("attrs", {}).get("level", 1) + " " + inner]
    if kind == "paragraph":
        return [inner]
    if kind in ("bulletList", "orderedList"):
        first = node.get("attrs", {}).get("order", 1) or 1
        return [("- " if kind == "bulletList" else f"{first + at}. ") + " ".join(_lines(item)).replace("\n ", "\n   ")
                for at, item in enumerate(content)]
    if kind == "tableRow":
        return ["| " + " | ".join("".join(_lines(cell)) for cell in content) + " |"]
    return [line for one in content for line in _lines(one)]


def text_of(doc):
    """The ADF document (or None) as plain text, one block after the other; "" for nothing."""
    if not isinstance(doc, dict):
        return ""
    return "\n\n".join("\n".join(_lines(block)) for block in doc.get("content") or []).strip()
