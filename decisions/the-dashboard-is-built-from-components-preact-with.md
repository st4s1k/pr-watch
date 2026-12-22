---
name: the-dashboard-is-built-from-components-preact-with
date: 2026-10-03
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The dashboard is built from components: Preact with htm, vendored, no build step.

One file,
`dashboard/vendor/preact-htm.js` (htm's standalone build with Preact and its hooks, about 5 KB gzip). It is inlined by
`dashboard/pages.py` as the page's own code (the policy stays `script-src 'unsafe-inline'`, with no other script and
no eval). No Node, no npm. A component is `dashboard/ui/<part>/<part>.js` with its `<part>.css` beside it. `ui/api.js`
is the only way to the server, `ui/store.js` holds each component's slice, and `ui/tokens.css` every colour, space and
radius. Preact's `render()` is synchronous, so a test reads the new DOM in the call that changed it. The terminal's
`xterm.js` and `addon-fit.js` (about 490 KB) load only when a terminal opens. A new library needs a line here saying
why.
Why: the maintainer wanted a solid, modular, readable codebase and wished for a framework to support components. The framework debate scored Preact+htm
790, modules + lit-html 783, Lit 766, Vue 591, React 590 (Vue out on the page's policy, React on Node and a build).

Retired (2026-12-22): `dashboard/`, with its components and its vendored scripts. The parts are now under "The window and the devboard share one egui toolkit".
