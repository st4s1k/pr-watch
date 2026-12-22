---
name: the-pages-fonts-are-shipped-and-served-without-the
date: 2026-10-08
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The page's fonts are shipped and served without the token; nothing else is.

Ubuntu Sans for titles, Noto Sans for the rest, chosen by the maintainer on 2026-10-08, live in `dashboard/fonts/` with their
licences, Latin and Cyrillic. `GET /fonts/<file>` (`dashboard/fontfiles.py`) answers the four files without the
token, after the host and phone checks; the page's policy allows `font-src 'self'`. Each file is named at 400,
500, 600 and 700 (`dashboard/fonts.css`), as in the accepted picture (`mockups/fontpairs/b6-noto`). A weight between
two takes the heavier one (550 shows as 600). The menu-bar panel keeps the system font.
Why: the app works offline, so the fonts cannot come from the web. An `@font-face` cannot add the token. The files are
public and say nothing about the Mac. One face per file with a weight range drew every 550 and 650 lighter
than the picture the maintainer chose.
Also (2026-10-08): the maintainer chose mockup A over mockup B (lifted cards, light and shadow: "3d is too
oldschool"). A CSS tweak of the old page was "barely changed" and disliked for its panels, cards and headings. Look
mockups are built from scratch, not as overrides of the old CSS, and show the other themes too ("there are also
other themes"). Flat surfaces, no shadows, no lifted cards, no top lights or bevels; colour only for state.

Retired (2026-12-22): `dashboard/fonts/`, `fontfiles.py` and `GET /fonts`; the window's fonts are set in `crates/ui/src/fonts.rs`. The look rule stands in "The app's look has one page of rules, read before any mockup or build".
