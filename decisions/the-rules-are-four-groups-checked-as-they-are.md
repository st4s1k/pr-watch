---
name: the-rules-are-four-groups-checked-as-they-are
date: 2026-10-06
section: product
state: in force
---

# The rules are four groups, checked as they are edited, with the effective settings under them.

Repo + author,
Authors, Each repo, Everyone, the most specific on top, each with its line and a dot on a rail. A login's zone goes
above a group's. A rule is a sentence whose words are its dropdowns (`ui/wordpick/`), dragged by its grip only within
its kind. A drop elsewhere is refused in red with its reason (`bin/settings/rulecheck.py` `refused`). A rule changes
group only by its words, landing at the top. The built-in rules (a lock, no ×, "Repos switch on/off" or "Automatic
review switch · Settings › Reviews" on the right) are the lowest line of their group, bound to their switches both
ways. A repo's reads "In ops, PRs get Full review" or "In trading, PRs are reviewed only when you ask". Everyone's one
line reads "PRs get Full review · approval manual · …" (its Only when you ask is the Automatic review switch off). One
that never decides says so in amber ("the rule above wins for every ops PR": `rulecheck.lost`). The fourth answer, the
notes and their gallery state add about 4 KB to the page, so tests/architecture.json's dashboard_bytes is raised. The
check (`bin/settings/rulecheck.py`, `POST /api/rules/check`, the one resolution in `bin/settings/rules.py` `matching`)
finds never applies, disagrees with, changes nothing (amber, never blocking Save) and "wins over" (grey). The grid
shows every repo × author cell, its deciding rule on hover. The page grows by about 43 KB (the components, their style
and gallery states): tests/architecture.json's dashboard_bytes raised. Looks: ~/.pr-watch-dev/mockups/specs/rules-groups-accepted.png,
~/.pr-watch-dev/mockups/specs/rules-grid-accepted.png, groups as ~/.pr-watch-dev/mockups/specs/rules-accepted.png B.
Why: the maintainer (2026-10-06): "not represented intuitively, maybe we should group them and be able to drag them
in the list, and validate if the rule order is valid, otherwise not allow dragging and write why as an error", "I'd
rather forbid cross specificity movements at all", then "lgtm" to both mockups.
