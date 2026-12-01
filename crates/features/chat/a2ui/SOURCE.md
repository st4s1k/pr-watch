# Where these files come from

They are copied from the A2UI repository, https://github.com/a2ui-project/a2ui, at commit
`780bb6f0803d90a237d47e9bf733d3389680968f` (their `main` on 2026-11-30). A2UI is licensed under Apache-2.0; the
license is in `LICENSE`.

| Here | There |
|---|---|
| `json/` | `specification/v1_0/json/` |
| `test/cases/` | `specification/v1_0/test/cases/` |
| `test/testing_catalog.json` | `specification/v1_0/test/testing_catalog.json` |
| `catalog.json` | `catalogs/basic/v1/catalog.json`, unchanged |

PR Watch changes none of them. Its check loads `catalog.json` under
`https://a2ui.org/specification/v1_0/catalog.json`, as `setup_catalog_alias` of their `run_tests.py` does, so
`agent_to_renderer.json` finds the catalog's components.

## What PR Watch's check uses

`instructions.md` is ours. PR Watch's check cuts `catalog.json` by `Drawn` (prw-core, `crates/core/src/a2ui/drawn.rs`):
it keeps the components the window draws and the functions it runs, and sets `instructions.md` as the catalog's
`instructions`. The case files still run against the uncut catalog. Left out, with why:

- Icon: the window has 32 icons of its own, and about 11 of the catalog's 59 names match. A Button's face is a Text.
- Image, Video and AudioPlayer: the window fetches nothing from an outside address, and egui plays no sound or film.
- DateTimeInput: egui has no date and time field. A session asks for a date with a TextField and a `regex` check.
- formatCurrency and formatDate: they need locale data and a date pattern language, and no crate on hand has them.
- `pluralize` gives the English forms only, `one` and `other`.
- `weight`, and the values `stretch`, `spaceBetween`, `spaceAround` and `spaceEvenly`: egui has no flex layout. They
  draw as `start`.
