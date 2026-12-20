---
name: one-folder-per-doc-docs-doc-readme-md-with-its
date: 2026-10-01
section: how-we-build
state: in force
---

# One folder per doc: `docs/<doc>/README.md`, with its pictures beside it; `docs/README.md` lists them.

The
picture scripts live in `docs/development/`. Settings has a folder per section (`docs/configuration/<section>/`). The
dashboard has one per part (`docs/using/<part>/`, with what it is for first, then each control). An item that adds or
changes a part or a control updates its page and picture in the same commit, as with the tour.
Why: the maintainer asked to organize docs into folders with READMEs and images so GitHub renders them immediately. They wanted thorough structured docs with screenshots alongside the walkthrough.
