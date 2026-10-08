"""A PR's own settings (RULE_KEYS) and whether automatic review takes it by itself (AUTO), resolved per repo and
author (DECISIONS.md, "Settings resolve per repo and author"). The settings in Reviews and the Automatic review switch
are the Everyone rules, a repo's own keys and its Auto review switch its built-in rules; rules on a repo, an author (a
login or a named group) or both set the rest. The most specific wins (rule_rank); of two of the same rank, the later
in config.json (Settings shows it higher). A rule that gives a review level turns automatic review on where it wins,
so a more specific rule overrides a switch that is off. Plain functions of the config: no file, no GitHub."""

LEVELS = [["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]]
LEVEL_NAMES = dict(LEVELS)
ON_BY_DEFAULT = ("suggest_conflicts", "investigate_checks")   # the short passes' switches (bin/shortpass.py)
RULE_SWITCHES = ("auto_approve", *ON_BY_DEFAULT)       # a rule's on/off settings
RULE_KEYS = ("review_level", *RULE_SWITCHES)           # the per-PR settings a rule may set
AUTO = "auto_review"                                   # automatic review takes the PR by itself: the switches' setting
REVIEWED = ("full", "comments")                        # the levels that turn automatic review on where they win
SWITCH_WORDS = {"auto_approve": ("auto approve", "manual approve"),   # a rule's switch on, off: in a rule's line
                "suggest_conflicts": ("suggest conflict fixes", "no conflict fixes"),
                "investigate_checks": ("investigate failing checks", "no check investigation")}
GLOBAL, OWN, SWITCH = "global", "repo", "switch"       # the sources of the built-in rules (matching())


def rule_repo(rule, repo):
    """True when the rule's repo part is this repo (owner/name, its short name or host/owner/name, any case)."""
    given = str(rule.get("repo") or "").strip().lower()
    return given in (repo["repo"].lower(), repo["name"].lower(), f"{repo['host']}/{repo['repo']}".lower())


def rule_rank(rule):
    """How specific a rule is, from the least: on a repo 1, a group 2, a login 3, a repo and a group 4, a repo and a
    login 5; 0 for a rule on nothing (never applied: Everyone holds only the built-in rules)."""
    author = 2 if str(rule.get("group") or "").strip() else 3 if str(rule.get("author") or "").strip() else 0
    on_repo = bool(str(rule.get("repo") or "").strip())
    return author + (2 if on_repo and author else 1 if on_repo else 0)


def groups_of(config, login):
    """The names of the groups `login` is in (any case)."""
    login = str(login or "").strip().lower()
    groups = config.get("groups") if isinstance(config.get("groups"), dict) else {}
    return {name.strip() for name, members in groups.items()
            if login and login in {str(member).strip().lower() for member in members or []}}


def valid(given):
    """The keys of RULE_KEYS `given` (a rule, a repo's entry) sets to a value they take."""
    return {key: given[key] for key in RULE_KEYS if key == "review_level" and given.get(key) in LEVEL_NAMES
            or key != "review_level" and isinstance(given.get(key), bool)}


def values_of(rule):
    """What a rule sets: its valid keys, and AUTO on where its level reviews."""
    found = valid(rule)
    if found.get("review_level") in REVIEWED:
        found[AUTO] = True
    return found


def global_values(config):
    """The Everyone rules: the settings in Reviews and the Automatic review switch."""
    level = config.get("review_level") if config.get("review_level") in LEVEL_NAMES else "full"
    review = config.get("auto_review") if isinstance(config.get("auto_review"), dict) else {}
    return {"review_level": level, "auto_approve": bool(config.get("auto_approve")),
            **{key: config.get(key) is not False for key in ON_BY_DEFAULT}, AUTO: review.get("enabled", True) is not False}


def matching(config, repo, login, groups=None):
    """Every rule that applies to a PR by `login` (in `groups`: by default the ones it is in) in `repo` (its entry),
    from the least specific to the most, the later winning: [(rank, name, values, source)]. source: GLOBAL, the
    repo's own keys (OWN), its switch (SWITCH: its Auto review off, above that repo's rules, as the dashboard's switch
    is never dragged) or a rule's index in config["rules"]. login None: anyone with no rule of their own."""
    login = str(login or "").strip().lower()
    groups = groups_of(config, login) if groups is None else set(groups)
    found = [(0, GLOBAL, global_values(config), GLOBAL),
             (1, repo["name"], valid(repo), OWN)]                # a repo's own keys never turn AUTO on
    for index, rule in enumerate(config.get("rules") or []):
        if not isinstance(rule, dict) or not rule_rank(rule):
            continue
        on_repo = bool(str(rule.get("repo") or "").strip())
        group, author = str(rule.get("group") or "").strip(), str(rule.get("author") or "").strip()
        if on_repo and not rule_repo(rule, repo) or group and group not in groups \
                or not group and author and author.lower() != login:
            continue
        name = " · ".join(part for part in (repo["name"] if on_repo else "", group or author) if part)
        found.append((rule_rank(rule), name, values_of(rule), index))
    if not repo.get("auto_review", True):
        found.append((1, repo["name"], {AUTO: False}, SWITCH))
    return sorted(found, key=lambda layer: layer[0])   # sorted() keeps the order within a rank


def resolve(layers):
    """{key: (value, layer)} of RULE_KEYS and AUTO: the last of `layers` (matching()) that sets each."""
    won = {}
    for layer in layers:
        for key, value in layer[2].items():
            won[key] = (value, layer)
    return won


def pr_settings(config, repo, author):
    """The per-PR settings (RULE_KEYS) and AUTO of a PR by `author` in `repo` (its entry), the most specific rule
    winning (matching()). Each reader calls this one. With "why": {key: what decided it, "global", "api", "Other
    team" or "api · Other team"}."""
    won = resolve(matching(config, repo, author))
    return dict({key: value for key, (value, _) in won.items()}, why={key: layer[1] for key, (_, layer) in won.items()})


def auto_off(config, repo, author):
    """Why automatic review does not take a PR by `author` in `repo` by itself: "" (it does), "off" (the Automatic
    review switch decides) or "repo off" (its repo's Auto review switch decides)."""
    value, layer = resolve(matching(config, repo, author))[AUTO]
    return "" if value else "off" if layer[3] == GLOBAL else "repo off"


def anyone_on(config):
    """True while automatic review may take some PR by itself: its switch on, or a rule that gives a review level on a
    watched repo (or any) and on a group with members (or a login, or anyone)."""
    groups = config.get("groups") if isinstance(config.get("groups"), dict) else {}

    def reaches(rule):
        repo, group = str(rule.get("repo") or "").strip(), str(rule.get("group") or "").strip()
        return (not repo or any(rule_repo(rule, entry) for entry in config.get("repos") or [])) \
            and (not group or any(str(login).strip() for login in groups.get(group) or []))
    return global_values(config)[AUTO] or any(isinstance(rule, dict) and rule_rank(rule) and values_of(rule).get(AUTO)
                                              and reaches(rule) for rule in config.get("rules") or [])
