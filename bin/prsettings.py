"""A PR's own settings (RULE_KEYS) and whether automatic review takes it by itself (AUTO), resolved per repo and
author (DECISIONS.md, "Settings resolve per repo and author"). Each rule answers one question, how its PRs are
reviewed (LEVELS), and AUTO follows from the answer that wins. The settings in Reviews and the Automatic review switch
are the Everyone rule, the very last; a repo's Auto review switch and its own keys its built-in rule, the lowest of
Each repo; rules on a repo, an author (a login or a named group) or both set the rest. The most specific wins
(rule_rank); of two of the same rank, the later in config.json (Settings shows it higher), and a repo's built-in rule
is below every rule on that repo. Plain functions of the config: no file, no GitHub."""

ASK = "ask"                                            # Only when you ask: no automatic pass; Review now runs a full one
LEVELS = [["full", "Full review"], ["comments", "Comments only"], [ASK, "Only when you ask"], ["none", "Not reviewed"]]
LEVEL_NAMES = dict(LEVELS)
EVERYONE_LEVELS = [level for level in LEVELS if level[0] != ASK]   # Settings › Reviews': its ask is the switch off
ON_BY_DEFAULT = ("suggest_conflicts", "investigate_checks")   # the short passes' switches (bin/shortpass.py)
RULE_SWITCHES = ("auto_approve", *ON_BY_DEFAULT)       # a rule's on/off settings
RULE_KEYS = ("review_level", *RULE_SWITCHES)           # the per-PR settings a rule may set
AUTO = "auto_review"                                   # automatic review takes the PR by itself: from the answer
PASS = "pass_level"                                    # the level a pass runs at: the answer, or a Review now's
REVIEWED = ("full", "comments")                        # the answers automatic review starts by itself
ASKED = ("off", "repo off", "rule")                    # auto_off()'s: Only when you ask, a Review now still runs
SWITCH_WORDS = {"auto_approve": ("auto approve", "manual approve"),   # a rule's switch on, off: in a rule's line
                "suggest_conflicts": ("suggest conflict fixes", "no conflict fixes"),
                "investigate_checks": ("investigate failing checks", "no check investigation")}
GLOBAL, OWN = "global", "repo"                         # the sources of the built-in rules (matching())


def rule_repo(rule, repo):
    """True when the rule's repo part is this repo (owner/name, its short name or host/owner/name, any case)."""
    given = str(rule.get("repo") or "").strip().lower()
    return given in (repo["repo"].lower(), repo["name"].lower(), f"{repo['host']}/{repo['repo']}".lower())


def rule_rank(rule):
    """How specific a rule is, from the least: on a repo 1, a group 2, a login 3, a repo and a group 4, a repo and a
    login 5; 0 for a rule on nothing (never applied: Everyone holds only the built-in rule)."""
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


def everyone_on(config):
    """The Automatic review switch."""
    review = config.get("auto_review") if isinstance(config.get("auto_review"), dict) else {}
    return review.get("enabled", True) is not False


def field_level(config):
    """What a review may do in Settings › Reviews."""
    return config.get("review_level") if config.get("review_level") in LEVEL_NAMES else "full"


def global_values(config):
    """The Everyone rule: the settings in Reviews; Only when you ask while the Automatic review switch is off, but for
    Not reviewed (never, as before the switches were rules)."""
    level = field_level(config)
    return {"review_level": level if everyone_on(config) or level == "none" else ASK,
            "auto_approve": bool(config.get("auto_approve")), **{key: config.get(key) is not False for key in ON_BY_DEFAULT}}


def repo_values(config, repo):
    """A repo's built-in rule: its own keys; its Auto review switch off answers Only when you ask, but where its PRs
    are Not reviewed. While the Automatic review switch is off for all (the repos' switches greyed), an answer of its
    own that starts reviews gives way to Everyone's. Both as before the switches were rules."""
    found = valid(repo)
    if not repo.get("auto_review", True) and found.get("review_level", global_values(config)["review_level"]) != "none":
        found["review_level"] = ASK
    elif found.get("review_level") in REVIEWED and not everyone_on(config):
        if global_values(config)["review_level"] == ASK:   # Everyone's Only when you ask decides
            del found["review_level"]
        else:                                              # Everyone's Not reviewed: its own, only when you ask
            found["review_level"] = ASK
    return found


def asked_level(config, repo, layer):
    """The level a Review now runs at where `layer` answers Only when you ask: a rule's, a Full review; a switch's, the
    level it gives when on (the repo's own, else the one in Settings › Reviews), so Comments only stays Comments only."""
    if isinstance(layer[3], int):
        return "full"
    own, field = valid(repo).get("review_level"), field_level(config)
    return own if own in REVIEWED else field if field in REVIEWED else "full"


def matching(config, repo, login, groups=None):
    """Every rule that applies to a PR by `login` (in `groups`: by default the ones it is in) in `repo` (its entry),
    from the least specific to the most, the later winning: [(rank, name, values, source)]. source: GLOBAL (the
    Everyone rule), OWN (the repo's built-in rule: below every rule on that repo) or a rule's index in
    config["rules"]. login None: anyone with no rule of their own."""
    login = str(login or "").strip().lower()
    groups = groups_of(config, login) if groups is None else set(groups)
    found = [(0, GLOBAL, global_values(config), GLOBAL), (1, repo["name"], repo_values(config, repo), OWN)]
    for index, rule in enumerate(config.get("rules") or []):
        if not isinstance(rule, dict) or not rule_rank(rule):
            continue
        on_repo = bool(str(rule.get("repo") or "").strip())
        group, author = str(rule.get("group") or "").strip(), str(rule.get("author") or "").strip()
        if on_repo and not rule_repo(rule, repo) or group and group not in groups \
                or not group and author and author.lower() != login:
            continue
        name = " · ".join(part for part in (repo["name"] if on_repo else "", group or author) if part)
        found.append((rule_rank(rule), name, valid(rule), index))
    return sorted(found, key=lambda layer: layer[0])   # sorted() keeps the order within a rank


def resolve(layers):
    """{key: (value, layer)} of RULE_KEYS: the last of `layers` (matching()) that sets each; AUTO from the answer
    that wins, with its layer."""
    won = {}
    for layer in layers:
        for key, value in layer[2].items():
            won[key] = (value, layer)
    level, layer = won["review_level"]
    won[AUTO] = (level in REVIEWED, layer)
    return won


def pr_settings(config, repo, author):
    """The per-PR settings (RULE_KEYS), AUTO and PASS of a PR by `author` in `repo` (its entry), the most specific rule
    winning (matching()). Each reader calls this one. With "why": {key: what decided it, "global", "api", "Other
    team" or "api · Other team"}."""
    won = resolve(matching(config, repo, author))
    level, layer = won["review_level"]
    won[PASS] = (asked_level(config, repo, layer) if level == ASK else level, layer)
    return dict({key: value for key, (value, _) in won.items()}, why={key: layer[1] for key, (_, layer) in won.items()})


def auto_off(config, repo, author):
    """Why automatic review does not take a PR by `author` in `repo` by itself while it is Only when you ask: ""
    (another answer: Not reviewed is refused by the pass itself), "off" (the Automatic review switch decides), "repo
    off" (its repo's Auto review switch) or "rule" (a rule says it)."""
    level, layer = resolve(matching(config, repo, author))["review_level"]
    return "" if level != ASK else {GLOBAL: ASKED[0], OWN: ASKED[1]}.get(layer[3], ASKED[2])


def anyone_on(config):
    """True while automatic review may take some PR by itself: its switch on, or a rule that answers Full review or
    Comments only on a watched repo (or any) and on a group with members (or a login, or anyone)."""
    groups = config.get("groups") if isinstance(config.get("groups"), dict) else {}

    def reaches(rule):
        repo, group = str(rule.get("repo") or "").strip(), str(rule.get("group") or "").strip()
        return (not repo or any(rule_repo(rule, entry) for entry in config.get("repos") or [])) \
            and (not group or any(str(login).strip() for login in groups.get(group) or []))
    return everyone_on(config) or any(isinstance(rule, dict) and rule_rank(rule) and reaches(rule)
                                      and rule.get("review_level") in REVIEWED for rule in config.get("rules") or [])
