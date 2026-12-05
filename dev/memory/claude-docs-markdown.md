---
name: claude-docs-markdown
description: "Add .md to a docs URL whenever the site supports it (Claude docs, AI Studio docs, Antigravity docs); the llms.txt indexes of Antigravity and Claude; the model pages the maintainer named"
metadata:
  type: reference
---

Read a docs page as markdown by adding `.md` to its URL whenever the site supports it. Try `.md` first, before the HTML page.

Known to work:
- https://platform.claude.com/docs and code.claude.com/docs (the maintainer, 2026-11-13 01:40: "all those claude docs (remember) can me suffixed with .md and downloaded/read").
- https://aistudio.google.com/docs, e.g. https://aistudio.google.com/docs/pricing.md (the maintainer, 2026-11-26: "I happen to know what aistudio pricing supports .md suffix").
- https://antigravity.google/docs, e.g. antigravity.google/docs/faq.md (used in topic agy-terms).

The two indexes to keep at hand (the maintainer, 2026-12-05 03:15). Fetch the index first to find a page's real address, then that page with `.md`:
- https://antigravity.google/llms.txt (Antigravity and agy). Its pages sit at `antigravity.google/docs/<name>`, for example `docs/subagents.md` and `docs/sidecars.md`, not under `docs/cli/`.
- https://platform.claude.com/llms.txt (Claude, the API and the Agent SDK).

**Why:** the markdown page is smaller and complete; the HTML fetch of the pricing page was cut at 100k characters.
**How to apply:** on any docs link, fetch `<url>.md` first; fall back to the HTML page only if that fails. Write links in notes with `.md` too.

The model pages the maintainer named as a great source (2026-11-13):
- https://platform.claude.com/docs/en/models/overview
- https://platform.claude.com/docs/en/about-claude/models/choosing-a-model

Local copies live in the model-picker skill's references, see [[model-picker-sources]].
