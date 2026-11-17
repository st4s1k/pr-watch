---
name: the-other-panels-and-the-menus-are-look-a-too
date: 2026-10-09
section: how-we-build
state: in force
---

# The other panels and the menus are look A too; every list pages with ‹ 1 2 ›.

The Logs sheet's tabs and link are
the page's (`ui/tabbar/`), and its days are headings in the title font. Every log row (Recent, Activity, each Logs
tab) is one look (`ui/logrow/logrow.css`, with a plain 16 px icon, no tinted box and the faint line). Errors' Health
and a release's version are headings; Logs, Errors, Sessions and What's new split rows by the faint
line. The menus, the tour's card, the toast and the "?" tip have no shadow, only their edge. Recent,
Activity and Sessions page with one part (`ui/pager/`); after a press the keyboard stays on that button,
else on the page shown. The page grows about 2.2 KB (the pager, the row look): `dashboard_bytes` raised.
Why: the spec of "One look across the app" (`specs/applook-rows.md`, point 10: "the other panels take the same
surfaces, headings, switches and spacing"), and Activity's and Sessions' pages still said Previous / Next.
