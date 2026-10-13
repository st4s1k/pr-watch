---
name: rules-model-settled
description: "the review rules model the maintainer settled 2026-10-06 (most specific wins, switches are rules, higher wins, no cross-group drag), queued as one L item"
metadata:
  node_type: memory
  type: project
  originSessionId: 91641b9c-ea39-475f-9f89-425e92ea9259
  modified: 2026-10-06T00:29:55.766Z
---

Queued (inbox 29, then the Queue) as "Rules in four groups, the switches as built-in rules, checked on Save, with an
effective settings grid"; spec dev/specs/rules-model.md, looks specs/rules-groups-accepted.png
and specs/rules-grid-accepted.png. Settled with the maintainer, in this order:
- the most specific rule wins: Everyone < a repo < a group < a login < repo + group < repo + login;
- every switch is a rule: a repo's Auto review is the Each repo rule ("that's exactly why I steered you in this
  direction"), the global Automatic review is the Everyone rule, no hard stop ("I don't want to worry about global
  rules when I set a specific rule"); stopping everything is Shut down or Manual;
- the list shows the most specific group on top and higher wins everywhere; stored order unchanged, shown reversed;
- no drag between groups at all ("I'd rather forbit cross specificity movements at all"); a rule's words decide its
  group;
- Save checks: never applies, disagrees with, changes nothing; an effective settings grid, the deciding rule on hover.

**Why:** "not represented intuitively", "how can we guarantee they are not contradictory?". **How to apply:** don't
reopen these; if the build or the maintainer asks, point at the spec. Related: [[settle-before-queue]].

**Changed 2026-10-08** (queued "Each rule answers one question ..."; mockups/rules-defaults A): the switches are the
LOWEST rule of their kind (a repo's at the bottom of Each repo, the global one last of all), not above that repo's
rules; one question per rule with four answers: Full review · Comments only · Only when you ask (= Auto review off) ·
Not reviewed. The maintainer: "the locked rules will be at the bottom at lower priority?" then "ok".
