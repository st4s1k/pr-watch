---
name: the-architecture-check-is-never-raised
date: 2026-10-19
section: how-we-build
state: in force
---

# The architecture check is never raised.

`tests/architecture.json` holds every count (loose files, file sizes,
`dashboard_bytes`) as a ceiling that only goes down. When `test_architecture` fails, the tests job queues a bug for
the release that grew the code ("<file> grew past its limit in vX.Y.Z"). That bug moves or splits the code;
nobody raises the number. Reverses "The architecture counts follow what shipped" (2026-10-19). Why: the counts were
raised twice (2026-10-19, 2026-10-22) after the growth had shipped, so the check never held. On 2026-10-22, the maintainer approved both.

Then (2026-12-17, the dev chat's pick, item the-shape-guard-compares-a-change-with-t): the Rust guard counts (loose
functions, long and near-same functions, layout, allow lines, text matches) no longer sit in a file. Each change is
counted against the main it was made on, by the same counter, and may not raise any count. So no file holds a number
that anybody could raise, and a change is judged by what it did, not by what others landed. Why: a file with the sum of
the whole repo made 2 changes that were green alone turn main red (2026-12-17 12:07 to 13:08), 5 ships cured the same
line each, and the merge driver for it had been dead since the Python app went.
