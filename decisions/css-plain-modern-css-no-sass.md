---
name: css-plain-modern-css-no-sass
date: 2026-11-14
section: how-we-build
state: retired
---

# (Retired 2026-12-22) CSS: plain modern CSS, no Sass.

`@layer base, components, themes` (the pages' own CSS in base until
it moves, each component's in components, the tokens in themes). A component uses the tokens only, never a
colour value. Native nesting waits until the app's lowest macOS has it (13.0 has not, before Safari 16.5): flat
selectors until then. A class that a rule styles alone (`.name { … }`) belongs to one part. `pages.rs` block
`page_rules` refuses a second part that styles it (on 2026-11-14 the New ticket draft took My tickets' `.tkl2` and
split into two columns). `ui/button/button.css` sits in base, served right after the tokens and before
the pages' own CSS. So their button rules keep winning, until the button allow-list (the `buttons` rows
of `KEPT` in `pages.rs` block `page_rules`) is empty.
Why: the maintainer asked about using CSS, SCSS, or Sass; modern CSS gives layers and custom properties without a build step.

Retired (2026-12-22): all CSS of the app. That a part uses only tokens stands in "Sizes, colours and spacing come only from shared tokens" and "Every visual component has a style sheet in every theme".
