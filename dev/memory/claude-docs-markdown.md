---
name: claude-docs-markdown
description: "Add .md to a docs URL when the site supports it (Claude docs, AI Studio docs, Antigravity docs); llms.txt indexes of Antigravity + Claude; the 2 model pages the maintainer named"
metadata:
  type: reference
---

Read docs as markdown: add `.md` to the URL when the site supports it; try `.md` first, HTML only if it fails; write links in notes w/ `.md` too. Why: smaller + complete; HTML fetch of the pricing page cut at 100k chars.
Works:
- https://platform.claude.com/docs, code.claude.com/docs (2026-11-13 01:40 "all those claude docs (remember) can me suffixed with .md and downloaded/read").
- https://aistudio.google.com/docs, e.g. https://aistudio.google.com/docs/pricing.md (2026-11-26 "I happen to know what aistudio pricing supports .md suffix").
- https://antigravity.google/docs, e.g. antigravity.google/docs/faq.md (used in topic agy-terms).
Indexes (2026-12-05 02:47): fetch the index to find a page's real address, then that page + `.md`:
- https://antigravity.google/llms.txt (Antigravity + agy): pages at `antigravity.google/docs/<name>`, e.g. `docs/subagents.md`, `docs/sidecars.md`, not under `docs/cli/`.
- https://platform.claude.com/llms.txt (Claude, API, Agent SDK).
Model pages the maintainer named as a great source (2026-11-13): https://platform.claude.com/docs/en/models/overview, https://platform.claude.com/docs/en/about-claude/models/choosing-a-model. Local copies: model-picker skill's references, [[model-picker-sources]].
