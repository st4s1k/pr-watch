---
name: settings-wears-the-dashboards-look-from-one-link
date: 2026-11-04
section: how-we-build
state: retired
---

# (Retired 2026-12-22) Settings wears the dashboard's look from one link, and General shows the page's name first (2026-11-04).

Every htmx
page links `/look.css` (the dashboard's fonts, shared rules, buttons and fold caret, read from its own files). So no
button or fold marker is the browser's, and the page has a header with `‹ Dashboard`. View › Dashboard ⌘1 loads the
dashboard when the window shows another page of the same server. General's Title is shown first, so 39 settings show
first, not 38. Why: on 2026-10-31, the maintainer noted settings differed from the old page. General said "Your name on this page" and
showed no field. On 2026-11-03 the only way back was the menu bar app (the item "Settings in Rust" part 1).
Then (2026-11-06): the title in the dashboard's header renames in place. A double-click makes it a field in the title's
own font, size and colour. It has the underline of the typed fields (dotted until 2026-11-06, solid now). What you type
shows as the title. Enter saves through this setting's save (Undo last save works). Escape puts the old title back. A
click away saves, as Finder's rename does. An empty title keeps the old one. The hover says "Double-click to rename".
The maintainer asked to double-click the header title to edit it inline with an underline. It keeps its font style and size and saves on click away like Finder.
Then (2026-12-15): there is no Title setting. General no longer shows the page's name, the header rename is gone, and
notifications always say "PR Watch". A `title` left in `config.json` is ignored. Why: on 2026-12-15, the maintainer approved queuing the title removal.

Retired (2026-12-22): `/look.css`, the page's header and its Title setting. That there is no Title setting stands in "Settings has 8 sections in Plus and 6 in base PR Watch".
