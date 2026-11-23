---
name: the-htmx-pages-plumbing-pages-rss-crate-a-fold
date: 2026-10-31
section: how-we-build
state: retired
---

# (Retired 2026-11-23) The htmx pages' plumbing: pages.rs's crate, a fold sends the state it will have, the live stream is the one address without the token (2026-10-31).

The pages live in `crates/features/pages` (templates, the packed copy, the live reload,
the vendored htmx at `/vendor/htmx.js`); prw-serve only merges its routes. A fold's summary posts `open=1` or `open=0`
(the state a click gives it) and the answer is its new summary. So a phone and a Mac that disagree still end with the
db saying what the last click did. And htmx runs with eval off, same-origin requests only and no history (it keeps
nothing in the browser). The pages' CSP is `script-src 'self' 'unsafe-inline'` (htmx is a file of ours). The live
reload's stream (`/_tower-livereload/event-stream`) needs no token. The Host and client rules still hold, and it
exists only while the templates are read from a folder. Why: rust-install part 1 (the spec's "The page's small memory"
and "Templates"), built so the screens of the next parts only add templates.
Retired (2026-11-23, the dev chat added this). Part 36 of the queue item "The window moves to egui" deleted
`crates/features/pages`, the htmx pages and the live reload. Nothing replaced it: the egui window reads `prw serve`'s
`/api/...` addresses. The name stays.
