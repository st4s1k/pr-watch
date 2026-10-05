# My PRs: the prompts push, so the next review sees the fix

The maintainer (2026-10-01): "I also need the ability to recheck my prs, cause I've already pasted the prompts into
the session and fixed them, still shows old fixes". What happened: the findings' prompts end with "do not push", so
the session said "I'll fix them locally without pushing"; the private review reads GitHub only, so the card kept the
old findings at the same head. A recheck at the same head would find the same things and spend usage.

Build:
- `promptOf()` (dashboard/index.html): one finding and several end with "Change only what this needs, add or fix
  the test, run the tests, then commit and push." (no "do not push"). Copy all as prompt the same.
- A My PRs card reviewed at its current head, with open findings, says under its status, muted: "Fixed them? Commit
  and push: the next review starts by itself." With automatic review off: "... push, then Review now." (Review now
  shows once the head moved, as today.)
- After a push the card already says "Pushed since the review of …"; with automatic review on the private review
  runs again by itself (the My PRs rule): check it does, and that the old findings show as "since <old head>:
  N fixed, M new" after it.
- DECISIONS.md, the My PRs rule: "Its prompts end with commit and push: a fix only on the Mac is one the next review
  cannot see." Why: the maintainer's words above.
- Tests: the prompt text for one and several findings ends with "commit and push" and has no "do not push"; the
  card line shows at the current head with open findings, not with none or after a push; the automatic second pass
  after a push (fake gh, new head) runs and shows fixed/new.
