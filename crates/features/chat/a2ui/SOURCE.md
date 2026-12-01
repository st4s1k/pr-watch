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
