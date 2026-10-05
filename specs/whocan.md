# Settings per repo and author (replaces "Whose PRs get reviewed: Allow list or Deny list")

The maintainer (2026-09-30, auth#208): "we have one repo with two subteams, one java, one dot net, we are all acme,
but I can't approve their PRs cause it's another team's repo, pr watch can still review them, so we need to be able to
configure what actions are possible per person, or list of people". On auth#208 (by a .NET developer) the pass
approved at 14:35:15; the maintainer dismissed it by hand at 14:36:26: "I'm not part of that team".
This item replaces the queued "Whose PRs get reviewed: Allow list or Deny list" (remove that one from WORK.md in
this commit); its DECISIONS rule is rewritten here. Then: "this should be a situation of configs per repo & author,
to generalize".

## Generalized: rules on (repo, author)
Every per-PR setting resolves in layers, most specific wins: global → repo → author (a login or a group) →
repo + author. A rule = a match (repo: any or one; author: any, a login, or a list) and the settings it sets.
Settings a rule may set (only these; each keeps its meaning from today): the review level below, automatic review
(on/off), notifications for that PR's events, the size limit (max_lines), the daily limit counting, the Stale-main
guard (while it exists), working hours. What today lives per repo (Auto review, Guard switches, limits) becomes a
repo rule; config.json keeps reading the old keys (migrated in place, nothing lost). One function resolves the
settings for (repo, author) and every reader calls it.

## The review level (the setting this started from)
One of three, set by any rule layer (default Full review):
- **Full review** (default): lock, comments, verdict (approve or request changes), triage note — as today.
- **Comments only**: the pass reads and posts its findings as comments and the triage note; never a lock (no
  REQUEST_CHANGES), never an approval, never a change request; its verdict is a plain COMMENT review ("Reviewed:
  2 comments, nothing blocking from me" / "Reviewed: nothing to add"). The Your turn card and notifications stay.
- **Not reviewed**: no Your turn card, no pass, no review notifications; shown folded ("Not reviewed: 3"), never hidden.
Groups are named sets of authors, defined once and used in any rule, any repo (e.g. "Harbor .NET": riley-scott, morgan-hill, pat-chen, alex-kim).
A login in two groups in the same layer: the later rule in the list wins, and Settings warns. The old Allow/Deny wish is covered:
"Only these" = default Not reviewed + a list at Full review; "Everyone but these" = a list at Not reviewed.
- The Stale-main guard ignores the levels (merge safety, not reviews) while it exists.
- Team presets carry the groups and levels. The built-in acme preset: auth → group "Harbor .NET" (the four logins
  above, from auth's PR history: their PRs touch svc-door-harbor/) at Comments only.

## Where it is read (one rule, one function)
The watcher (cards, notifications, queueing a pass), the dashboard (card, folded line, Review now: a Comments-only PR
says "comments only" on its button), the background session (the prompt tells the pass its level; `start-pass`
does not lock and `end-pass` refuses approve/request for a Comments-only PR, so a model slip cannot approve), the
pr-review skill (a "comments only" mode: same method, COMMENT verdict, no lock).

## UI
Settings → "Rules": a table, one row per rule: Repo (any / one) · Author (anyone / login / group) · what it sets
(review level, auto review, notifications, size limit, …); Add rule; groups edited in one place (name + logins,
with login autocomplete from the repos' recent authors). A card's hover says which rule decided its level
("auth · Harbor .NET → Comments only"). The per-repo switches in Repos stay as shortcuts that write repo rules.
The setup page: the same, folded under "Advanced", filled by the preset.

## Tests (fake gh)
Layer order (global < repo < author < repo+author) for each setting; the old per-repo keys read as repo rules;
a Comments-only author: the pass posts comments and a COMMENT verdict, no lock, no approval (end-pass refuses
--verdict approve, exit non-zero, nothing posted); Not reviewed: no card, no pass, folded line; repo rule beats
global; group membership; preset applies the groups; a config without the keys = Full review for all (as today).
DECISIONS: replace "Whose PRs get reviewed is a rule per repo..." with "Settings resolve per repo and author" and the
maintainer's three quotes.

## Also: automatic approval, a setting of its own, off by default
The maintainer: "I want automatic approval to be togglable, off by default, global and per repo".
- `auto_approve` (bool, default **false**), resolved like every other setting (global → repo → author/group →
  repo + author/group), so it is global and per repo (and per group when wanted).
- Off: a Full-review pass that finds nothing outstanding does not approve. It still takes its lock off, posts the
  triage note ("Nothing outstanding") and a COMMENT verdict ("Reviewed: nothing outstanding, ready for approval").
  end-pass refuses `--verdict approve` while it is off (exit non-zero, nothing posted), so a model slip cannot
  approve. Findings and change requests work as today.
- The card of such a PR moves to a band **Ready for your approval** (under Your turn): the reviewed head, "nothing
  outstanding", and an **Approve** button that posts the approval as you (a short body: "Approved: reviewed at
  <head>"); only while the head is still the reviewed one (a new push: the card goes back to its normal band). A
  menu-bar panel row too. Approve from the page follows Comments only / Not reviewed (never offered there).
- On: as today (the pass approves by itself when nothing is outstanding).
- Settings: in the Rules table as a column "Approve by itself" and, at the top of Reviews, the global switch
  "Approve by itself when nothing is outstanding" (off), with its why in plain words (you stay the one who signs
  off; pr-watch prepares it). Setup page: the same switch, off. The existing install gets it off after the update
  (the default), said once in the changelog.
- Tests: off → no APPROVE ever posted by a pass (end-pass refuses), the Ready for your approval card, Approve posts
  one approval at the reviewed head and refuses at a newer head; on → as today; repo rule on while global off.
