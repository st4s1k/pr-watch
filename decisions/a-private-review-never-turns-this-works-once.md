---
name: a-private-review-never-turns-this-works-once
date: 2026-10-03
section: product
state: in force
---

# A private review never turns "this works once another service ships" into "Do not merge".

It says it once,
as a heads-up in its summary. It names which service must ship what. Never as a finding, because an open finding
holds Merge. "Do not merge" stays for what the merge itself breaks, such as the build, data, a contract. A rule in
the pr-review skill's private mode.
Why. The maintainer (2026-10-03), when a private review turned "deploy after the other service sends `result`"
into "Do not merge before". He said "not a hard blocker, just an inter service communication hiccup". Where a
merge to main deploys by itself, holding it holds the deploy for nothing. Queued 2026-10-08 ("queue 123").
