---
name: settings-resolve-per-repo-and-author-the-first-is
date: 2026-10-02
section: product
state: in force
---

# Settings resolve per repo and author; the first is what a review may do.

Rules on a repo, an author (a login or a
named group) or both set a PR's settings. The most specific wins. The order is a repo and a login, a repo and a group,
a login, a group, a repo, then everyone (`bin/settings/rules.py` `rule_rank`). Of two of the same kind, the later in
config.json wins, and Settings shows it higher. Each rule answers one question, how these PRs are reviewed, with four
answers. Full review: PR Watch starts it by itself. Comments only: the short "reviewing" lock while the pass runs,
then comments and a closing comment, never an approval or a change request. End-pass refuses them. Only when you ask:
no automatic pass. Review now runs a Full review, or under a switch's the level that switch gives when on, so Comments
only stays Comments only (`pass_level`). Not reviewed: no pass by itself. Review now runs Comments only, never an
approval or a change request. There is no card in Your turn, shown folded, never hidden. A switch off over it changes
nothing. Whether automatic review takes a PR follows from the answer that wins (`AUTO`). The switches are the
defaults, the lowest rule of their kind. A repo's Auto review is that repo's built-in rule, below every rule on that
repo (off means Only when you ask). So your rules on that repo win, on or off. The Automatic review switch and the
settings in Reviews are the Everyone rule, the very last. Off means Only when you ask, so Review now runs while it is
off. While it is off, a repo's own answer that starts reviews gives way to it, as the repos' switches are greyed. In
config.json `ask` is a rule's (or a repo's) `review_level`. A repo's `auto_review: false` and `auto_review.enabled:
false` read as `ask`, so an old config resolves as before but for a repo rule over its own switch. No hard stop above
the rules; Shut down or Manual stop every review. Team presets carry the groups and rules.
Why: the maintainer needed per-person or list configuration for reviews in another team's repo where they cannot approve PRs. They generalized this to per-repo and per-author configs. It replaces the queued
Allow/Deny list ("white/black lists per repo", "and global"), because Not reviewed covers both. Comments only locks
too (2026-10-02), since the PR stays under review and should not merge until finished (a Comments-only pass showed no progress on GitHub). Then (2026-10-06), they asked how to prevent contradictory rules, approved prioritizing login over group, and picked ordering most specific rules on top everywhere. For switches as rules, they treated toggles as undeletable built-in rules so global settings do not override specific repo or author rules. Then (2026-10-08), a repo's Auto review on sat locked above Not reviewed. They noted the inverted priority hid the difference between Auto review off and Not reviewed. They moved locked rules to the bottom and approved mockups/rules-defaults A (the word a plain select, as every rule word).
Then (2026-10-15), on ops #148 and platform #310 under Not reviewed with no button, the maintainer asked to trigger a review manually. They approved Review now on Not reviewed cards running Comments only while staying folded under Not reviewed.
