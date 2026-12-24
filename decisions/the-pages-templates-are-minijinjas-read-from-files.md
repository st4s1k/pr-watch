---
name: the-pages-templates-are-minijinjas-read-from-files
date: 2026-10-30
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The pages' templates are minijinja's, read from files while developing and packed into the binary in a release (2026-10-30).

The setup screens, Settings and, after the switch, every htmx card are minijinja templates (Jinja
syntax, `.html` files, every value escaped). A debug build reads the files at run time through minijinja-autoreload
and builds the environment again when one changes. tower-livereload reloads the open page by itself, so an HTML change
shows on the real page with no rebuild and no restart. A release packs the same files into the binary
(minijinja-embed) and watches nothing. Undefined names fail (strict undefined), so the end-to-end test that renders
every page catches a typo. That is the check askama made when the code compiled, moved to a test. The crates, from
crates.io that day, are minijinja, minijinja-autoreload and minijinja-embed 2.24.0 (the 2.x line since 2024-04-28).
3.0 is three weeks old, and its autoreload crate is still an alpha. Also tower-livereload 0.10.3
(the Rust plan, in git's history until 2026-12-22, "Crates"). It replaces askama 0.16.1 ("The page moves to htmx, card by card"). askama
compiles the templates into prw, so each HTML change needs a rebuild and a restart. So "with hot reloading, its
changes are made live on the real page" ("The Rust move is ripped off like a bandaid", 6cd17073f) would not hold.
minijinja reads them at run time, like Thymeleaf.
Why: on the 2026-10-30 quiz, the maintainer picked minijinja because they wanted live template reloading without rebuilding for every layout tweak.

Retired (2026-12-22): the templates and the crates that read them. Nothing replaces it.
