"""A mockup page with neutral names, for the pictures that go into PR Watch's tracked files (side-by-side.py). PR
Watch's rule: no personal or company strings in tracked files; mockups show real ticket keys, repos and teammates'
names (found 2026-10-13: parts 1 to 4 of "My PRs' opened card ..." put them in tests/looks/). Swapped in the page's
text and in a field's shown value, never in its tags, styles or scripts:
- a ticket key (XYZ-3937) becomes API-3937, as the dashboard's gallery writes them; API- and ABC- keys stay;
- PR Watch's config: each repo's name, GitHub name and owner, your login, the GitHub host, the Jira site and team,
  the reference repos' folders;
- the words in neutral-words.txt and in this Mac's neutral-words.local.txt (git ignores it): teammates' names,
  the company's words;
- each login and name in PR Watch's authors.json (in the config's state_dir): a gallery one (dora-ivy, Dora Ivy);
  found 2026-10-13: a teammate's login was only there.
A picture inside the page (a screenshot) is blurred: its words cannot be swapped."""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
WORDS = os.path.join(HERE, "neutral-words.txt")                     # in git: its form, and no real word
LOCAL = os.environ.get("NEUTRAL_WORDS") or os.path.join(HERE, "neutral-words.local.txt")   # this Mac's real words
CONFIG = (os.environ.get("NEUTRAL_CONFIG")                            # the tests' own
          or os.path.join(os.path.dirname(os.path.dirname(HERE)), "config.json"))   # the clone's, whose dev/ this is
REPOS = ["api", "web", "billing", "ledger", "jobs", "search", "auth", "reports"]   # the gallery's first
PEOPLE = ["dora-ivy", "ana-lee", "bo-reid", "dan-moss", "eli-park", "fay-wu", "mia-kos", "nico-ray", "sam-oak",
          "tia-park", "zoe-hart"]                                    # the gallery's logins (dashboard/ui/dropdown)
KEY = re.compile(r"(?<![\w-])([A-Z][A-Z0-9]{1,9})-(\d+)(?!\w)")       # XYZ-3937, XYZ-023
KEPT = {"API", "ABC", "PAY", "UTF", "ISO", "SHA", "RFC", "HTTP", "TLS", "ADR"}   # the gallery's and the tour's keys,
                                                                                 # and names that only look like one
TAG = re.compile(r"(<[^>]*>)")
SHOWN = re.compile(r'(\b(?:value|placeholder)\s*=\s*")([^"]*)(")', re.I)   # a tag's words that show on screen
COMMON = {"www", "github", "com", "net", "org", "io", "atlassian"}    # a host's words that name nobody
BLUR = ('<style>img:not([src$=".svg"]):not([src^="data:image/svg"]) { filter: blur(5px); }</style>')   # screenshots


def listed(path=WORDS):
    """A word list's pairs: (real, neutral)."""
    pairs = []
    with open(path) as words:
        for line in words:
            real, _, neutral = line.split("#", 1)[0].partition("=")
            if neutral.strip():
                pairs.append((real.strip(), neutral.strip()))
    return pairs


def known():
    """Every pair: neutral-words.txt's, then this Mac's own list's (LOCAL), when it has one."""
    return listed(WORDS) + (listed(LOCAL) if os.path.isfile(LOCAL) else [])


def hosts(address, neutral):
    """A host and its words that may name the company: github.corp.com → github.example.com, and corp → acme."""
    name = re.sub(r"^\w+://|/.*$", "", address if isinstance(address, str) else "")
    return [(name, neutral)] + [(word, "acme") for word in name.split(".") if word.lower() not in COMMON]


def read_json(path):
    """A JSON file's object; {} when there is none, or it is broken."""
    try:
        with open(path) as source:
            found = json.load(source)
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def words_only(pairs):
    """The pairs whose real word is long enough to swap: a word of 1 or 2 letters is in too many others."""
    return [(real, neutral) for real, neutral in pairs if isinstance(real, str) and len(real) >= 3]


def configured(path=CONFIG):
    """The real words in PR Watch's config, each with its neutral one; none when there is no config."""
    config = read_json(path)
    if not config:
        return []
    pairs = hosts(config.get("jira_site"), "example.atlassian.net") + hosts(config.get("github_host"),
                                                                         "github.example.com")
    pairs += [(config.get("me"), "you"), (config.get("jira_team"), "Team")]
    for at, repo in enumerate(config.get("repos") or []):
        neutral = REPOS[at] if at < len(REPOS) else f"repo{at + 1}"
        owner, _, github = (repo.get("repo") or "").partition("/")
        pairs += [(repo.get("repo"), f"acme/{neutral}"), (github, neutral), (repo.get("name"), neutral),
                  (owner, "acme")]
    for at, folder in enumerate(config.get("reference_repos") or []):
        if isinstance(folder, str):
            pairs.append((os.path.basename(folder.rstrip("/")), "reference" if at == 0 else f"reference-{at + 1}"))
    return words_only(pairs)


def people(data):
    """authors.json's logins, each with its display name (None when it has none), a login once in any case:
    {"names": {"<host>/<login>": {"name"}}, "prs": [["<repo>#<n>", login]]} (bin/cards/authors.py)."""
    found, seen = {}, set()

    def add(login, name):
        if isinstance(login, str) and login and login.lower() not in seen:
            seen.add(login.lower())
            found[login] = name if isinstance(name, str) else None
    names, prs = data.get("names"), data.get("prs")
    for key, value in names.items() if isinstance(names, dict) else ():
        add(key.rpartition("/")[2], value.get("name") if isinstance(value, dict) else None)
    for pair in prs if isinstance(prs, list) else ():
        if isinstance(pair, list) and len(pair) == 2:
            add(pair[1], None)
    return found


def authors(path=CONFIG):
    """Each login and name in PR Watch's authors.json with a gallery one, in the logins' order: the first login
    becomes dora-ivy, its name Dora Ivy. Your own login is the config's ("you"), and so is your name."""
    config = read_json(path)
    folder = config.get("state_dir")
    if not isinstance(folder, str) or not folder:
        return []
    found = people(read_json(os.path.join(os.path.expanduser(folder), "authors.json")))
    me = config.get("me") if isinstance(config.get("me"), str) else ""
    logins, pairs = {login.lower() for login in found}, []

    def named(login, neutral):                         # a name the cache could not read is the login itself
        name = found[login]
        return [(name, neutral)] if name and name.lower() not in logins else []
    others = sorted((login for login in found if login.lower() != me.lower()), key=str.lower)
    for at, login in enumerate(others):
        neutral = PEOPLE[at] if at < len(PEOPLE) else f"user-{at + 1}"
        pairs += [(login, neutral)] + named(login, " ".join(part.capitalize() for part in neutral.split("-")))
    for login in found:
        if me and login.lower() == me.lower():
            pairs += named(login, "you")
    return words_only(pairs)


def pairs(path=CONFIG):
    """Every real word with its neutral one: the word lists', the config's and authors.json's."""
    return known() + configured(path) + authors(path)


def same_case(found, neutral):
    """The neutral word in the found word's case: BRUNO → LENA, Bruno → Lena, bruno → lena."""
    if len(found) > 1 and found.isupper():
        return neutral.upper()
    if found.islower():
        return neutral.lower()
    return neutral[:1].upper() + neutral[1:] if found[:1].isupper() else neutral


def named(words):
    """One regular expression for the words, in any case, each whole or one part of a CamelCase name (found
    2026-10-14: "InvoiceGradingConfig.java" passed). A word starts at the name's start, or at a capital after a
    small letter or a digit; it ends at the name's end, or before a capital or a digit. So "nxtInvoice" is caught,
    and "borders" keeps its "orders". Read alike by Python and by readwords.swift (ICU)."""
    alternatives = "|".join(re.escape(word) for word in words)
    return (r"(?i:(?:(?<![A-Za-z0-9])|(?-i:(?<=[a-z0-9])(?=[A-Z])))(" + alternatives
            + r")(?:(?![A-Za-z0-9])|(?-i:(?=[A-Z0-9]))))")


def swap(text, pairs):
    """The text with its ticket keys and real words made neutral."""
    text = KEY.sub(lambda m: m.group(0) if m.group(1) in KEPT else f"API-{m.group(2)}", text)
    reals = sorted({real.lower(): neutral for real, neutral in pairs}.items(), key=lambda pair: -len(pair[0]))
    if not reals:
        return text
    lookup = dict(reals)
    words = re.compile(named(real for real, _ in reals))
    return words.sub(lambda m: same_case(m.group(1), lookup[m.group(1).lower()]), text)


def page(html, pairs):
    """The page with neutral names in its text and its pictures blurred."""
    parts, inside = TAG.split(html), None
    for at, part in enumerate(parts):
        if at % 2:                                     # a tag: a style or a script's text is not the page's text
            name = re.match(r"</?\s*(\w+)", part)
            name = name.group(1).lower() if name else ""
            if part.startswith("</"):
                inside = None if name == inside else inside
            elif name in ("style", "script"):
                inside = name
            if not inside:
                parts[at] = SHOWN.sub(lambda m: m.group(1) + swap(m.group(2), pairs) + m.group(3), part)
        elif not inside:
            parts[at] = swap(part, pairs)
    html = "".join(parts)
    at = html.lower().find("</head>")
    return html[:at] + BLUR + html[at:] if at >= 0 else BLUR + html
