---
name: a-component-gallery-gallery-shows-every-component
date: 2026-11-13
section: how-we-build
state: in force
---

# A UI kit: `/ui-kit` shows every component in each of its states, and opens in a PR Watch window

Was: A component gallery: `/gallery` shows every component in each of its states.

, side by side, in the theme of
`?theme=`; `?only=<part>` shows one. Only on the Mac. Each component gives its named states (fixture props). A test
renders the gallery in every theme and fails on an error, a cut text or a colour too faint to read. A new
component is not done without its states there; mockups and docs pictures can come from it.
Why: the maintainer: "you're fluent in HTML/CSS so previews, mockups, features, are a strong forte here".
Then (2026-11-13, the maintainer): `dashboard/ui/` stays the library of parts, and `/gallery` is the page that
shows them. On `/gallery` each state gets a box with the part's settings (its fixture). The part redraws
as you type, and a template part redraws through the server. Was: the gallery only drew each state.
Why: the maintainer, 01:24, asked for the UI kit as a library folder plus a web page "I can click, tinker
with, see how each element acts"; 01:32, "Keep dashboard/ui" to [ui-kit-page-1]. It folds into the tools
item design-system-catalogue, not a second page.
Then (2026-11-13). The maintainer, 14:14, said "ok" to the catalogue, and at 14:45 "yes to your picks" for
[design-system-11] and [design-system-7]. `/gallery` is now the parts catalogue. It has an index at the left, a group
per kind (button, row, card, bar, dialog, menu, fold, other) and a row per part. Each part names its kind and a note
in `part(...)`. A control draws five states. A control is a button, row, menu, fold, switch or field. The five are
normal, hover, disabled, busy and error. A state it cannot have is a reason in `lacks`, written "None. <why>". Where
nobody has looked, it says "None. Not checked.", but never for a hover where the part's own CSS has a `:hover` rule.
That is drawn with the `.hovered` class. A state is never guessed. The catalogue draws today's truth and
changes no look. A part drawn by a Rust template (`my_prs`, in `crates/features/pages/gallery/`) is drawn from the
real template by the server. A box's change asks `POST /gallery/part` for it. Three tests hold the rule.
Every part folder gives states or sits on a list with a reason. Every control gives its five. Every
template is in the catalogue or has a reason. A tour reads only states a part has. A template part is
drawn through the page's own render, with its names (token, theme, docs). The render test comes back
as a page test of the tests lane, not in a tools commit. A bug or tools commit has no page test. It
opens `/gallery` in the Mac's headless shell, once per theme, and fails on an error, a cut text or a
faint colour. A second holds the fixture box (it draws what is typed and nothing else). A tests item
adds both with the tests job's step that runs them. It queues the faults the first run finds, so no release ends red
on them. Where no shell is found they print one line and skip.
Why: a mockup redrew parts by hand, and they drifted from the real ones.
Then (2026-11-15). `prw gallery` opens `/gallery` of the running serve in the browser, as `prw setup` opens
`/setup`. `prw gallery --json` prints the address with its token and opens nothing. The devboard's top bar gets an
icon-only button, Lucide `swatch-book`, left of Status, with a hover text. It runs the word, so it shows the
installed release, not main. At 1100 pt "follows changes" drops out of the bar. Why: nothing opened the page; its
address needs a token only PR Watch knows. The maintainer, 01:03, "gallery should open with a button in
devboard, maybe a small icon in status bar"; 12:34, icon only and the installed gallery; 13:02, "B1 swatch-book".

Then (2026-11-17). The gallery is renamed the UI kit: the page is `/ui-kit` and the word is `prw ui-kit`. The word and
the devboard's button open it in a window of the PR Watch app, as the app shows its own page, not in the browser.
Why: the maintainer, 02:42, "I'd rename it to ui-kit, instead of gallery"; 02:43, "can UI kit open in a separate
webkit window? or something like that, instead of browser?", and "Change, then VIP both" to the two items.
