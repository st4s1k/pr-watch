---
name: the-dashboard-is-built-from-components-preact-with
date: 2026-10-03
section: how-we-build
state: in force
---

# The dashboard is built from components: Preact with htm, vendored, no build step.

One file,
`dashboard/vendor/preact-htm.js` (htm's standalone build with Preact and its hooks, about 5 KB gzip). It is inlined by
`dashboard/pages.py` as the page's own code (the policy stays `script-src 'unsafe-inline'`, with no other script and
no eval). No Node, no npm. A component is `dashboard/ui/<part>/<part>.js` with its `<part>.css` beside it. `ui/api.js`
is the only way to the server, `ui/store.js` holds each component's slice, and `ui/tokens.css` every colour, space and
radius. Preact's `render()` is synchronous, so a test reads the new DOM in the call that changed it. The terminal's
`xterm.js` and `addon-fit.js` (about 490 KB) load only when a terminal opens. A new library needs a line here saying
why.
Why: the maintainer: "it should have a solid foundation of a well written code base, robust, modular, easy to
read", "I wish we used a framework, it would allow us to use components". The framework debate scored Preact+htm
790, modules + lit-html 783, Lit 766, Vue 591, React 590 (Vue out on the page's policy, React on Node and a build).
