# Rules in four groups, the switches as built-in rules, checked on Save, with the effective settings grid

The maintainer (2026-10-06): "not represented intuitively, maybe we should group them and be able to drag them in the
list, and validate if the rule order is valid, otherwise not allow dragging and write why as an error, also autoreview
can be a rule ... the toggle is just a heuristic, a shortcut, and those rules could be undeletable, hardwired into the
rule set", then "how can we guarantee they are not contradictory? is there a topology we could use, or some theory?",
then "lgtm" to both mockups. Looks, accepted: `specs/rules-groups-accepted.png` (the list) and
`specs/rules-grid-accepted.png` (the checks and the grid). Replaces the queued "Settings → Repos & rules: each rule
reads as a sentence; groups one line each" (its sentence rows, "default (<value>)", the hover naming where a default
comes from, and its groups-one-line-each part are all kept here: specs/rules-sentences.md).

## The model (unchanged resolution, now shown)

A rule covers a rectangle of the repo × author grid: one cell (repo + author), a row (a repo), a column (an author or
a group), or the whole grid (Everyone). The smaller rectangle wins; of two of the same kind, the one the list shows higher (prwatch.pr_settings: the later
in config.json, as today; the page shows each group in reverse, so higher wins on screen while nothing already saved
changes its winner). So every PR gets one value per setting: no true contradiction is possible.

In one sentence (the maintainer: "and the rule becomes pretty simple now doesn't it? by specificity"): **the most
specific rule wins.** New in this item, a finer step (the maintainer: "ok"): a rule on one login is more specific than
a rule on a group, at both author levels (Authors and Repo + author), so "PRs by riley-scott" beats "PRs by dotnet"
whatever their order. The order (the higher wins) is left only for two rules of the same kind that overlap: two
groups sharing a person, or two rules on the same repo; the Save check flags those as "disagrees with". Specificity
order, from least: Everyone < a repo < a group < a login < a repo + a group < a repo + a login.

## The list (rules-groups-accepted.png)

- Four groups, the most specific on top (the maintainer: "yes" to flipping it so that higher wins everywhere):
  Repo + author, Authors, Each repo, Everyone last as the fallback (inside the two author groups, login rules above
  group rules: they win over them); one note under the title: "Higher wins: a more specific rule always sits above;
  where two of the same kind overlap, drag the one that should win up.", each with its line ("wins over Everyone"…)
  and a rail with a dot per group; rules read as sentences, the words are their dropdowns (specs/rules-sentences.md).
- **Built-in rules** (drawn lock, faint tint, no ×, where the switch lives on the right): Everyone: "Automatic review <on|off>" (the
  Automatic review switch) and "Reviews are <level> · approval <…> · conflicts <…>" (Settings → Reviews); Each repo: one per watched repo, "In <repo>, Auto review
  <on|off>" (its switch in Repos). Changing one here flips its switch on the dashboard and the other way round: the
  switch is a shortcut to that rule. They cannot be removed or dragged.
- **The maintainer's decision** ("that's exactly why I steered you in this direction"): a repo's Auto review off is now
  a rule at the Each repo level, so a more specific rule can turn reviews back on for some authors there (the platform case: platform off,
  "In platform, PRs by acme get Full review" still reviews acme). The global Automatic review switch is the Everyone
  rule, no hard stop above the others (the maintainer: "I don't want to worry about global rules when I set a specific
  rule"): off, only PRs a more specific rule turns on are reviewed by themselves. To stop every review: Shut down (or
  Manual, which stops the checks). Auto-rebase and Enable Auto-fix stay switches
  on My PRs (they concern your own PRs, not who a review is for).
- **Drag** by the grip within a group (the order matters only there: the higher wins); a drag into another group is
  refused: the dashed drop line in red, "can't drop here", and the reason under the lifted rule ("An author's rule
  always wins over a repo's, wherever it sits: it stays in Authors or Repo + author.").
- **Dragged into a more specific group, a custom rule asks for what it lacks** (the maintainer: "if I move a rule into
  a higher specificity, a custom rule, that is not hardwired, it should ask for missing details"): dropped into Repo +
  author from Authors, it reads "In [choose a repo ▾], PRs by acme get Full review" with that word's dropdown open
  and lit; dropped there from Each repo, "In platform, PRs by [choose who ▾] …"; from Everyone's level (a rule with
  neither), both. Esc or a click away before choosing puts it back where it was; until chosen it is marked "needs a
  repo" in red and Save names it. Built-in rules never move. Dragged into a less specific group, it stays refused with
  its reason (that would widen it silently).

## The checks on Save (rules-grid-accepted.png, left)

Computed exactly from the watched repos and the groups' members (finite), shown in amber under the rule, never
blocking Save:
- **Never applies** (shadowed): more specific or higher rules cover every PR it matches, for every setting it sets.
- **Disagrees with … for <login>: the higher wins** (overlap at the same level with different values).
- **Changes nothing** (redundant): it sets what would apply anyway.
- And, plain grey, "wins over <rule> for <who>" where it overrides another.
(Theory: the anomalies of firewall rule tables, Al-Shaer & Hamed 2004: shadowing, correlation, redundancy.)

## Effective settings (rules-grid-accepted.png, right)

Under the rules: repos down, the groups across plus "anyone else" (and a login named in a rule), each cell what a PR
there gets (Full review green, Comments only blue, Not reviewed grey, approval in the key when it is the same
everywhere, else in the cell); hovering or focusing a cell names the rule that decided and why it won. It follows
unsaved edits at once.

## Kept

The same config (`rules`, `groups`, the switches' keys); rules written by hand keep working; the page's checks use
the rules in bin/setup.py RULES and the resolution in prwatch.pr_settings (one source, no second copy in the page:
the server answers the grid and the checks). DECISIONS: "Settings resolve per repo and author" gains the groups, the
built-in rules, the repo and global switches as rules that a more specific rule always beats, with the maintainer's words; "A pass
starts only if its switches say so" changes for a repo's switch. Docs (Settings → Repos & rules), the tour's stop and
the gallery's states follow.

## Tests

Plain functions: the groups' order; a login rule beats a group rule whatever their order, at both author levels; a drag across groups refused with its reason; built-in rules from the switches and
back; each check (never applies, disagrees, changes nothing) on small configs; the grid's cells and the deciding rule;
the repo switch off overridden by a repo + author rule; the global switch off overridden the same way. One page test: drag within
a group saves the new order; the grid follows an unsaved edit.
