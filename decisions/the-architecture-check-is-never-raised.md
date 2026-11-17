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
raised twice (2026-10-19, 2026-10-22) after the growth had shipped, so the check never held. The maintainer,
2026-10-22: "yes to both".
