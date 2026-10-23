"""How each kind of source is read: a site's HTML pages, a repository's Markdown files, or a guide spread over a
repository's files. Each reader returns a Fetched: the files to write, where each came from, and the version.

A new kind is one more reader in KINDS."""
import collections
import json
import re
import sys
from urllib.parse import urljoin

sys.dont_write_bytecode = True                     # no __pycache__ beside the skill's files: an app stays as signed
import html2md                                     # noqa: E402  (beside this file)
from web import Stop, licensed, page               # noqa: E402

Fetched = collections.namedtuple("Fetched", "files origins version")
LINK = re.compile(r"(!?)\[([^\]\n]*)\]\(([^)\s]*)\)")
IMAGE_TAG = re.compile(r"(<img\b[^>]*?\bsrc=\")([^\"]*)(\"[^>]*>)")
HREF = re.compile(r"(\bhref=)\"([^\"]*)\"")


def html_pages(source, get):
    """A site's pages, each converted; the licence checked on its licence page, else on every page."""
    files = {}
    if source.get("licence_page"):
        licensed(page(get, source["licence_page"]), source, source["licence_page"])
    for name, url in source["pages"]:
        text = page(get, url)
        if not source.get("licence_page"):
            licensed(text, source, url)
        _, markdown = html2md.convert(text, url, source["root"], source.get("skip", ()), source.get("marks", {}))
        if not markdown:
            tag, attribute, part = source["root"]
            raise Stop(f"{url} has no text in a {tag} whose {attribute} holds \"{part}\" any more, so its layout "
                       "changed.")
        files[name] = markdown
    return Fetched(files, list(source["pages"]),
                   "Living web pages, no edition. Each was taken as published on the date above.")


def raw_url(source, path):
    return f"https://raw.githubusercontent.com/{source['repo']}/{source['branch']}/{path}"


def repo_version(source, get):
    """The commit the files come from, after the licence file is checked."""
    licensed(page(get, raw_url(source, source["licence_file"])), source, f"{source['repo']}'s {source['licence_file']}")
    commit = json.loads(page(get, f"https://api.github.com/repos/{source['repo']}/commits/{source['branch']}"))
    return f"Commit {commit['sha'][:12]} of {source['repo']}, branch {source['branch']}."


def front_matter(text):
    """(its title, the Markdown after it)."""
    match = re.match(r"\A---\n(.*?)\n---\n", text, re.S)
    if not match:
        return "", text
    line = next((one[len("title:"):].lstrip(" ") for one in match.group(1).split("\n") if one.startswith("title:")),
                None)                                      # a plain loop, not a pattern: the page is GitHub's text
    if line is None:
        return "", text[match.end():]
    line = line[1:] if line[:1] in ("'", '"') else line
    return (line[:-1] if line[-1:] in ("'", '"') else line), text[match.end():]


def clean(markdown):
    """The site generator's own tags out ({% … %} and {{ … }}), and the padding in table rows."""
    text = re.sub(r"\{%.*?%\}|\{\{.*?\}\}", "", markdown, flags=re.S).strip()
    return "\n".join(re.sub(r" {2,}", " ", line) if line.lstrip().startswith("|") else line
                     for line in text.split("\n"))


def whole(target, live_url, live_root):
    """`target` as a whole address, or None when it cannot be one: no live site, an anchor, an empty mailto."""
    if re.match(r"[a-z][a-z0-9+.-]*:.", target):              # whole already: https://…, mailto:…@…
        return target
    if not live_url or not target or target.startswith("#") or target.endswith(":"):
        return None
    if target.startswith("~/"):                                # the docs set's own root
        target = live_root + target[2:]
    return re.sub(r"[.]md(?=#|$)", "", urljoin(live_url, target))


def whole_links(markdown, live_url, live_root):
    """Links and images made whole against the page's address on its live site, so they still work from the copy,
    in Markdown and in raw HTML. A link that cannot be made whole keeps only its words, and such an image goes."""
    def link(match):
        image, words, target = match.groups()
        found = whole(target, live_url, live_root)
        return f"{image}[{words}]({found})" if found else "" if image else words

    def picture(match):
        found = whole(match.group(2), live_url, live_root)
        return match.group(1) + found + match.group(3) if found else ""

    def attribute(match):
        found = whole(match.group(2), live_url, live_root)
        return f'{match.group(1)}"{found}"' if found else match.group(0)
    markdown = LINK.sub(link, markdown)
    markdown = IMAGE_TAG.sub(picture, markdown)
    return HREF.sub(attribute, markdown)


def as_page(text, live_url=None, live_root=None):
    """(title, Markdown) of one repository file."""
    title, body = front_matter(text)
    return title, whole_links(clean(body), live_url, live_root)


def headings(markdown):
    """(line number, level) of each heading, code blocks left out."""
    found, fenced = [], False
    for number, line in enumerate(markdown.split("\n")):
        if line.startswith("```"):
            fenced = not fenced
        match = None if fenced else re.match(r"(#{1,6}) ", line)
        if match:
            found.append((number, len(match.group(1))))
    return found


def under(markdown, depth):
    """The page's headings moved so its highest one sits just under a heading of `depth`; none deeper than 6."""
    found = headings(markdown)
    if not found:
        return markdown
    shift = depth + 1 - min(level for _, level in found)
    lines = markdown.split("\n")
    for number, level in found:
        lines[number] = "#" * min(6, level + shift) + lines[number][level:]
    return "\n".join(lines)


def live_url(source, path):
    """A repository file's address on the live site, when the source has one."""
    root = source.get("live_root")
    return root + path[len(source["repo_dir"]):-len(".md")] if root else None


def repo_files(source, get):
    """A repository's Markdown files, one file each, under their own title."""
    version = repo_version(source, get)
    files, origins = {}, []
    for name, path in source["pages"]:
        title, body = as_page(page(get, raw_url(source, path)), live_url(source, path), source.get("live_root"))
        files[name] = (f"# {title}\n\n" if title and not body.startswith("# ") else "") + body + "\n"
        origins.append((name, f"https://github.com/{source['repo']}/blob/{source['branch']}/{path}"))
    return Fetched(files, origins, version)


def guide_order(navigation, key):
    """The page paths of one menu in a Jekyll navigation file, in its order."""
    block = re.search(rf"^{key}:\n(.*?)(?=^\S|\Z)", navigation, re.M | re.S)
    return [href.strip("/") for href in re.findall(r"href: *['\"]?([^'\"\n]+)", block.group(1))] if block else []


def repo_guide(source, get):
    """A guide spread over many files, joined into one in its menu's order."""
    version = repo_version(source, get)
    order = guide_order(page(get, raw_url(source, source["navigation"])), source["menu"])
    if not order:
        raise Stop(f"{source['repo']}'s {source['navigation']} has no \"{source['menu']}\" menu any more.")
    parts = []
    for slug in [source["menu"]] + order:
        first = slug == source["menu"]
        is_section = first or slug.count("/") == 1
        path = f"{source['pages_dir']}/{slug}/index.md" if is_section else f"{source['pages_dir']}/{slug}.md"
        title, body = as_page(page(get, raw_url(source, path)))
        depth = 1 if first else 2 if is_section else 3
        parts.append("#" * depth + " " + title + "\n\n" + under(body, depth))
    origin = f"https://github.com/{source['repo']}/tree/{source['branch']}/{source['pages_dir']}/{source['menu']}"
    return Fetched({source["joined"]: "\n\n".join(parts) + "\n"}, [(source["joined"], origin)], version)


KINDS = {"html": html_pages, "repo-files": repo_files, "repo-guide": repo_guide}
