"""A PR's own settings (RULE_KEYS), resolved per repo and author: the review level, the approval and the short
passes' switches (DECISIONS.md, "Settings resolve per repo and author"). Rules on a repo, an author (a login or a
named group) or both set them; the most specific wins. Plain functions of the config: no file, no GitHub."""

LEVELS = [["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]]
LEVEL_NAMES = dict(LEVELS)
ON_BY_DEFAULT = ("suggest_conflicts", "investigate_checks")   # the short passes' switches (bin/shortpass.py)
RULE_SWITCHES = ("auto_approve", *ON_BY_DEFAULT)       # a rule's on/off settings
RULE_KEYS = ("review_level", *RULE_SWITCHES)           # the per-PR settings a rule may set
SWITCH_WORDS = {"auto_approve": ("auto approve", "manual approve"),   # a rule's switch on, off: in a rule's line
                "suggest_conflicts": ("suggest conflict fixes", "no conflict fixes"),
                "investigate_checks": ("investigate failing checks", "no check investigation")}


def rule_repo(rule, repo):
    """True when the rule's repo part is this repo (owner/name, its short name or host/owner/name, any case)."""
    given = str(rule.get("repo") or "").strip().lower()
    return given in (repo["repo"].lower(), repo["name"].lower(), f"{repo['host']}/{repo['repo']}".lower())


def rule_author(config, rule):
    """(the logins a rule's author part names, lower case; its name on a card): a group's members and its name, or
    one login; (None, None) for a rule on anyone."""
    if str(rule.get("group") or "").strip():
        members = (config.get("groups") or {}).get(rule["group"].strip())
        return {str(login).strip().lower() for login in members or [] if str(login).strip()}, rule["group"].strip()
    if str(rule.get("author") or "").strip():
        return {rule["author"].strip().lower()}, rule["author"].strip()
    return None, None


def pr_settings(config, repo, author):
    """The per-PR settings (RULE_KEYS) of a PR by `author` in `repo` (its entry), resolved in layers, most specific
    wins: global (config.json's own keys) < the repo (its entry's keys, then rules on that repo) < the author (rules
    on a login or a group, any repo) < repo and author; within a layer, the later rule wins. Each reader calls this
    one. With "why": {key: what decided it, "global", "api", "Other team" or "api · Other team"}."""
    level = config.get("review_level") if config.get("review_level") in LEVEL_NAMES else "full"
    settings, why = {"review_level": level, "auto_approve": bool(config.get("auto_approve")),
                     **{key: config.get(key) is not False for key in ON_BY_DEFAULT}}, {}
    login = str(author or "").strip().lower()
    layers = [(1, repo["name"], {key: repo[key] for key in RULE_KEYS if repo.get(key) is not None})]
    for rule in config.get("rules") or []:
        if not isinstance(rule, dict):
            continue
        if str(rule.get("repo") or "").strip() and not rule_repo(rule, repo):
            continue
        logins, name = rule_author(config, rule)
        if logins is not None and login not in logins:
            continue
        on_repo = bool(str(rule.get("repo") or "").strip())
        layer = (1 if on_repo else 0) + (2 if logins is not None else 0)
        if layer:
            layers.append((layer, " · ".join(part for part in (repo["name"] if on_repo else "", name) if part), rule))
    for _, name, rule in sorted(layers, key=lambda layer: layer[0]):   # sorted() keeps the order within a layer
        for key in RULE_KEYS:
            value = rule.get(key)
            if key == "review_level" and value in LEVEL_NAMES or key != "review_level" and isinstance(value, bool):
                settings[key], why[key] = value, name
    return dict(settings, why={key: why.get(key, "global") for key in RULE_KEYS})
