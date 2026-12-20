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
Why. On 2026-10-03, a private review turned "deploy after the other service sends `result`" into "Do not merge before". The maintainer noted it was an inter-service communication hiccup rather than a hard merge blocker. Where a
merge to main deploys by itself, holding it holds the deploy for nothing. Queued 2026-10-08 for batch 123.
