# The foundation: components, CSS per component, and guard tests for clean code

The maintainer (2026-10-03): "this kind of scrutiny is important throughout the app, but it should have a solid
foundation of a well written code base, robust, modular, easy to read, best practices, relevant design patterns", "I
wish we used a framework, it would allow us to use components", ran a framework debate (Preact+htm 790, modules +
lit-html 783, Lit 766, Vue 591, React 590; Vue out on the CSP, React on Node and test bridges), "how about using css,
scss, sass" → plain modern CSS, then "it would be your responsibility to keep everything modular and clean, and SOLID",
"ok". Today: dashboard/index.html 4,794 lines (296 functions, innerHTML), server.py 3,952, prwatch.py 3,104 (191
functions), background.py 2,462.

Build (no visible change anywhere; every test green before and after):
1. **Preact + htm**, vendored as its standalone UMD file in dashboard/vendor/ and inlined by server.py like COMMON_JS
   (the CSP stays `script-src 'unsafe-inline'`; no 'self', no eval). `render()` is synchronous: tests that change the
   page and read the DOM in one call keep working. No Node, no build step.
2. **Layout:** dashboard/ui/<part>/<part>.js and <part>.css per component; dashboard/ui/store.js (the one `state`,
   subscribe/notify; the poll writes it); dashboard/ui/api.js (the only place that calls the server: get/post; tests
   swap it); dashboard/ui/tokens.css (every colour, space, radius as a custom property per theme, from common.css's
   theme blocks). server.py joins and inlines the component JS and CSS in a fixed order. Page functions the tests call
   stay on window.
3. **CSS:** plain modern CSS, native nesting, `@layer base, components, themes`, components use tokens only.
4. **First component, the proof:** the Repos list of the side column moved into ui/repos/ (no visible change), using
   store, api and tokens; its tests unchanged and green.
5. **Guard tests (tests/test_architecture.py), each a ratchet against a committed baseline that may only go down:**
   lines of the four big files; number of call sites of `gh` outside the GitHub module and of `datetime.now`/`time.time`
   outside the clock (prwatch.clock); hardcoded colours (hex/rgb/hsl) in CSS outside tokens.css/theme blocks;
   `fetch(`/`post(` outside ui/api.js in ui/; and hard limits for new files: ≤ 400 lines per module, one component per
   file, no shadow DOM; an htm check that fails on `={` or `>{` (JSX habit, `{x}` instead of `${x}`).
6. **DECISIONS.md, "How we build":** the framework, the CSS rules, SOLID in this app's terms (S one job per module or
   component; O new states as table rows; L same data contract for look-alike parts; I props only what is used; D
   GitHub, clock, files, network behind one swappable module each), the ratchet, with the maintainer's words.
7. **The audit, as the item's last step (read-only):** map the four big files into components (dashboard) and modules
   (Python: config, github, state files, times, errors/report, hours; server: routes per area; background: queue,
   sessions, records), and write the move-out items as specs + inbox items (`queue-add.py`), each one module or one
   component, no visible change, ordered so parents move before children (Preact renders top-down).

**Performance and weight are rules, measured by tests** (the maintainer: "framework-wise, tech stack wise, performance is
important, quick updates, callbacks, no heavy libraries and bloat"):
- Third-party code: only vendored, no npm; each library ≤ 10 KB gzip, all always-loaded third-party JS together ≤ 15 KB
  gzip (Preact + htm ≈ 5 KB). Anything bigger loads only when used: xterm.js (488 KB) is fetched when a terminal opens,
  never with the page (check it is so today; make it so if not). A new library needs a line in DECISIONS saying why.
- Fine-grained updates: the store notifies per slice; a component re-renders only when its slice changed (memo /
  shallow compare); the 1 s timers (ages, countdown) touch only the elements that show time, never re-render a list.
- Budgets as tests (headless Chrome, fixture data, the slow end of the test Mac): the dashboard's first render ≤ 150 ms
  after its data arrives, a state change re-renders ≤ 16 ms, the panel's first render ≤ 80 ms; the page's always-loaded
  JS + CSS ≤ 120 KB uncompressed. Each a ratchet: a build may make them better, never worse without a DECISIONS line.

**A component gallery, for mockups, docs and visual checks** (the maintainer: "you're fluent in HTML/CSS so previews,
mockups, features, are a strong forte here"). Each component file exports its states (named fixture props: "ok",
"checking", "manual", "after hours", "shut down", "long title", …). `GET /gallery` (Mac only, token as any page)
renders every component in every state, side by side, in the theme picked with ?theme=; ?only=<component> narrows it.
No library: the components and their fixtures. The tools' screenshot scripts (panel-states.py, page-shots.py) are
replaced by one shot of the gallery; docs pictures come from it; a test renders the gallery in every theme and fails on
a console error, a cut text (scrollWidth > clientWidth) or a contrast below the limit. A new component is not done
without its states in the gallery.

**Also write these, settled 2026-10-02/03 and not yet in the repo's docs** (this item edits DECISIONS.md anyway):
- DECISIONS.md, "Product": **The word stays "check"** for the watcher's look at GitHub: Check now, checking, last
  check, every 1m. Why: the maintainer rejected Refresh and asked for a debate; four agents (plain words, developer,
  Mac conventions, devil's advocate) scored Check 9, Look 7, Poll 4, Fetch 4: his own word, "Manual: only Check now
  checks" is the rule word for word, ~490 strings vs ~24 collisions, and GitHub's own "checks" stay one click away.
  The button says "Check now" in words, never an icon (a second debate: words 11, ↻+words 9, ↻ 4, ▶ 0).
- DECISIONS.md, "How we build": **What repeats becomes code.** A step done by hand twice becomes a script in the
  tools or a pr-watch command (as start-pass / end-pass). Why: "if your doing something multiple times, the same thing
  with configurable variables, then it can be code instead of ai, saving the tokens".
- DECISIONS.md, "How we build", under the queue order: **a foundation item may go ahead of its size** when the items
  after it would otherwise be built the old way and moved again (this item, 2026-10-03: "just do your best to keep a
  neat codebase").
- DECISIONS.md, "Product": **Automatic review has no default limits.** No daily limit and no size limit unless the
  user sets one in Settings (as today). Why: the maintainer (2026-10-03): "no limit on reviews, that's what manual is
  here for I guess, I don't want to grapple now with UX of making limits default, and what values and maybe even off
  by default, too much for now".
- DECISIONS.md, "Product": **PR Watch is one developer's tool**: it helps a dev review many PRs, their own included;
  no team-lead view for now (load per person, other reviewers' queues); its purpose may be discussed again later. Why: the maintainer (2026-10-03): "no team lead view,
  it's a tool to help a dev review multiple PRs including his own".
- WORK.md, "Resume here" point 5: "one Sonnet reviewer" becomes "one reviewer (Opus)" (the decision "Every session and
  helper runs on Opus").
