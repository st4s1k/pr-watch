---
name: settings-wears-the-dashboards-look-from-one-link
date: 2026-11-04
section: how-we-build
state: in force
---

# Settings wears the dashboard's look from one link, and General shows the page's name first (2026-11-04).

Every htmx
page links `/look.css` (the dashboard's fonts, shared rules, buttons and fold caret, read from its own files). So no
button or fold marker is the browser's, and the page has a header with `‹ Dashboard`. View › Dashboard ⌘1 loads the
dashboard when the window shows another page of the same server. General's Title is shown first, so 39 settings show
first, not 38. Why: the maintainer, 2026-10-31: "settings is not the same". General said "Your name on this page" and
showed no field. On 2026-11-03 the only way back was the menu bar app (the item "Settings in Rust" part 1).
Then (2026-11-06): the title in the dashboard's header renames in place. A double-click makes it a field in the title's
own font, size and colour. It has the underline of the typed fields (dotted until 2026-11-06, solid now). What you type
shows as the title. Enter saves through this setting's save (Undo last save works). Escape puts the old title back. A
click away saves, as Finder's rename does. An empty title keeps the old one. The hover says "Double-click to rename".
The maintainer: "double click from main page on the title should make it an input, editable with an underline, but
keep the font style and size as it was when not editable, out would be like a preview before hitting enter and
saving"; on a click away: "no keep it as in finder".
Then (2026-12-15): there is no Title setting. General no longer shows the page's name, the header rename is gone, and
notifications always say "PR Watch". A `title` left in `config.json` is ignored. Why: the maintainer, 2026-12-15:
"go with the title queueing".
