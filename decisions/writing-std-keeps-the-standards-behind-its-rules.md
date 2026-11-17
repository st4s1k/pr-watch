---
name: writing-std-keeps-the-standards-behind-its-rules
date: 2026-10-09
section: product
state: in force
---

# writing-std keeps the standards behind its rules in `references/`, copied only where the licence allows.

Each rule names its source by path. A folder per source: the parts the rules use as Markdown, and a `SOURCE.md` with
the official address, date, version and licence. Google (CC BY 4.0), Diátaxis (CC BY-SA 4.0), GOV.UK (OGL v3.0) and
the US plain language guidelines (public domain) are copied from their sites. Microsoft is copied from its own public
repository (CC BY 4.0), because the live site's terms allow no copies. ASD-STE100 and ISO 24495 may not be passed on,
so their folders say where to get them, with our own summary. `references/fetch.py` fetches the copies again and stops
when a source moved or changed its licence. It runs where the skill is built, never in an installed copy, where it
would clash with the next update.
Why: the maintainer (2026-10-09): "I see that writing-std is pretty small and doesn't have those standards downloaded
from official sources as references".
