"""Turns one page of a style guide's site into Markdown: only the part that holds the text, without menus, buttons,
feedback widgets or scripts. Standard library only, so it runs wherever the skill does.

convert(html, url, root, skip, marks) -> (title, markdown). `root` is (tag, attribute, part of its value): the first
element that matches holds the text. `skip` lists parts of class names whose elements are left out; code is never
left out. `marks` gives the words for an empty element that shows only an icon, by its class. Links become
absolute, so they still work from the copy. The Markdown is None when the root is missing or holds no text."""
import html.parser
import re
from urllib.parse import urljoin

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}
DROPPED = {"script", "style", "template", "button", "svg", "nav", "noscript", "form", "select", "footer", "iframe",
           "img", "picture", "head"}
KEPT_CUSTOM = {"devsite-code"}                     # a site's own element that holds text; the others are page chrome
BLOCKS = {"p", "div", "section", "article", "main", "header", "aside", "blockquote", "ul", "ol", "li", "dl", "dt",
          "dd", "table", "pre", "hr", "figure", "figcaption", "details", "summary", "h1", "h2", "h3", "h4", "h5", "h6",
          "devsite-code"}
CODE = {"pre", "code", "devsite-code"}             # never left out for a class name
CLOSED_BY = {"p": {"p"}, "li": {"li"}, "dt": {"dt", "dd"}, "dd": {"dt", "dd"}, "tr": {"tr"}, "td": {"td", "th"},
             "th": {"td", "th"}}                   # an open tag the next one closes, as browsers do
EMPHASIS = {"strong": "**", "b": "**", "em": "*", "i": "*"}


class Node:
    def __init__(self, tag, attrs, parent):
        self.tag, self.attrs, self.parent, self.children = tag, dict(attrs), parent, []


class Tree(html.parser.HTMLParser):
    """The page as nodes; text stays as plain strings among the children."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.top = self.open = Node("#document", {}, None)

    def handle_starttag(self, tag, attrs):
        closes = {key for key, opened in CLOSED_BY.items() if tag in opened}
        if self.open.tag in closes:
            self.open = self.open.parent
        node = Node(tag, attrs, self.open)
        self.open.children.append(node)
        if tag not in VOID:
            self.open = node

    def handle_startendtag(self, tag, attrs):
        self.open.children.append(Node(tag, attrs, self.open))

    def handle_endtag(self, tag):
        node = self.open
        while node is not None and node.tag != tag:
            node = node.parent
        if node is not None and node.parent is not None:
            self.open = node.parent

    def handle_data(self, data):
        self.open.children.append(data)


def find(node, tag, attribute, part):
    """The first element under `node` with that tag whose attribute holds `part`."""
    for child in node.children:
        if isinstance(child, Node):
            if child.tag == tag and part in (child.attrs.get(attribute) or ""):
                return child
            found = find(child, tag, attribute, part)
            if found:
                return found
    return None


class Render:
    def __init__(self, url, skip, marks):
        self.url, self.skip, self.marks = url, tuple(skip), dict(marks)

    def dropped(self, node):
        if node.tag in DROPPED or (node.tag.startswith("devsite-") and node.tag not in KEPT_CUSTOM):
            return True
        classes = node.attrs.get("class") or ""
        return node.tag not in CODE and any(part in classes for part in self.skip)

    def mark(self, node):
        """The words for an icon-only element, or None."""
        found = [words for name, words in self.marks.items() if name in (node.attrs.get("class") or "").split()]
        return found[0] + " " if found else None

    def raw(self, node):
        return "".join(child if isinstance(child, str) else self.raw(child) for child in node.children
                       if isinstance(child, str) or not self.dropped(child))

    def inline(self, node):
        text = ""
        for child in node.children:
            if isinstance(child, str):
                text += re.sub(r"\s+", " ", child)
            elif not self.dropped(child):
                text += self.inline_one(child)
        return text

    def inline_one(self, node):
        if node.tag == "br":
            return "\n"
        if self.mark(node):
            return self.mark(node)
        inner = self.inline(node)
        if node.tag in EMPHASIS or node.tag in ("code", "kbd"):
            core = inner.strip()
            if not core:
                return inner
            if node.tag in EMPHASIS:
                core = EMPHASIS[node.tag] + core + EMPHASIS[node.tag]
            else:
                core = code_span(core)
            return inner[:len(inner) - len(inner.lstrip())] + core + inner[len(inner.rstrip()):]
        if node.tag == "a":
            href = node.attrs.get("href") or ""
            words = inner.strip()
            if not words or not href or href.startswith(("#", "javascript:")):
                return inner
            return inner[:len(inner) - len(inner.lstrip())] + f"[{words}]({urljoin(self.url, href)})" \
                + inner[len(inner.rstrip()):]
        return inner

    def blocks(self, node):
        """The node's children as Markdown blocks; text between blocks becomes a paragraph."""
        out, line = [], ""
        for child in node.children:
            if isinstance(child, Node) and self.dropped(child):
                continue
            if isinstance(child, Node) and child.tag in BLOCKS:
                out += paragraph(line)
                line = ""
                out += self.block(child)
            else:
                line += re.sub(r"\s+", " ", child) if isinstance(child, str) else self.inline_one(child)
        return out + paragraph(line)

    def block(self, node):
        tag = node.tag
        if tag in ("h1", "h2", "h3", "h4", "h5", "h6"):
            words = " ".join(self.inline(node).split())
            return ["#" * int(tag[1]) + " " + words] if words else []
        if tag == "pre":
            return ["```\n" + self.raw(node).strip("\n") + "\n```"]
        if tag == "hr":
            return ["---"]
        if tag in ("ul", "ol"):
            return self.items(node)
        if tag == "dl":
            return self.terms(node)
        if tag == "table":
            return self.table(node)
        if tag == "blockquote":
            return ["\n".join(("> " + line).rstrip() for line in "\n\n".join(self.blocks(node)).split("\n"))]
        return self.blocks(node)

    def items(self, node):
        lines, number = [], 1
        for child in node.children:
            if not isinstance(child, Node) or child.tag != "li" or self.dropped(child):
                continue
            marker = f"{number}. " if node.tag == "ol" else "- "
            number += 1
            lines.append(indented(marker, joined(self.blocks(child))))
        return ["\n".join(lines)] if lines else []

    def terms(self, node):
        """A term list: each term a bold item, its descriptions under it; a blank line before any later entry, so a
        description that ends in a table or a list never swallows the next one."""
        text, after_term = "", False
        for child in node.children:
            if isinstance(child, Node) and not self.dropped(child) and child.tag in ("dt", "dd"):
                if child.tag == "dt":
                    entry = "- **" + " ".join(self.inline(child).split()) + "**"
                else:
                    entry = indented("  ", "\n\n".join(self.blocks(child)))
                text += ("\n" if after_term else "\n\n") + entry if text else entry
                after_term = child.tag == "dt"
        return [text] if text else []

    def table(self, node):
        rows = []
        for row in rows_of(node):
            cells = [" ".join(" ".join(self.blocks(cell)).split()).replace("|", "\\|") for cell in row
                     if not self.dropped(cell)]
            if any(cells):
                rows.append(cells)
        if not rows:
            return []
        width = max(len(row) for row in rows)
        rows = [row + [""] * (width - len(row)) for row in rows]
        lines = ["| " + " | ".join(row) + " |" for row in rows]
        return ["\n".join([lines[0], "|" + "---|" * width] + lines[1:])]


def cells_of(node):
    return [cell for cell in node.children if isinstance(cell, Node) and cell.tag in ("td", "th")]


def rows_of(node):
    """A table's rows; cells straight under a thead, tbody or tfoot (no tr) make one row."""
    for child in node.children:
        if isinstance(child, Node):
            if child.tag == "tr":
                yield cells_of(child)
            elif child.tag in ("thead", "tbody", "tfoot"):
                if cells_of(child):
                    yield cells_of(child)
                yield from rows_of(child)


def code_span(text):
    """`text` as inline code: fenced by more backticks than any run inside it, padded when it starts or ends with
    one."""
    fence = "`" * (max((len(run) for run in re.findall(r"`+", text)), default=0) + 1)
    pad = " " if text.startswith("`") or text.endswith("`") else ""
    return fence + pad + text + pad + fence


def joined(blocks):
    """A list item's blocks: a list inside it follows its text directly, other blocks after a blank line."""
    text = ""
    for block in blocks:
        tight = re.match(r"(- |\d+\. )", block)
        text += ("\n" if tight else "\n\n") + block if text else block
    return text


def paragraph(line):
    text = "\n".join(" ".join(part.split()) for part in line.split("\n")).strip()
    return [text] if text else []


def indented(first, text):
    """`text` after a list marker, its later lines lined up under the first."""
    pad = " " * len(first)
    lines = text.split("\n")
    return first + lines[0] + "".join("\n" + (pad + line if line else "") for line in lines[1:])


def convert(page, url, root, skip=(), marks=None):
    tree = Tree()
    tree.feed(page)
    tree.close()
    render = Render(url, skip, marks or {})
    heading = find(tree.top, "h1", "", "") or Node("h1", {}, None)
    title = " ".join(render.inline(heading).split())
    holder = find(tree.top, *root)
    if holder is None:
        return title, None
    text = "\n\n".join(render.blocks(holder)).strip()
    if not text:
        return title, None
    if title and not re.search(r"^# ", text, re.M):
        text = "# " + title + "\n\n" + text
    return title, text + "\n"
