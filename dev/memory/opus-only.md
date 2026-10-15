---
name: opus-only
description: "The maintainer does not trust Sonnet: every session and subagent on pr-watch work uses Opus (the default), never Sonnet or Haiku"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 7a62e93f-ecd4-49db-8b50-81930dd27c30
  modified: 2026-09-29T18:03:09.853Z
---

Use Opus (the account default) for every pr-watch session, build, review and helper agent. Never pass `model: "sonnet"` or Haiku to an Agent, a workflow agent or `claude -p`.

**Why:** on 2026-09-29 the maintainer said "I don't trust sonnet ... prove it's worth the hallucination risk", then, after the numbers showed small items cost ~0.1 % of the week on Opus anyway, "keep opus ... get rid of sonnet".

One exception, the maintainer's own choice (2026-10-04, "yes and I want it configurable in settings"): PR Watch's background review sessions get a model per kind of review in Settings, and the private rechecks of the maintainer's own PRs run on Sonnet as a measured one-week trial. Builds, the runner and every helper agent of pr-watch development stay Opus.

2026-10-15 21:23: the bug runner and the tools runner were set to Sonnet, effort high, on the dev board (dev/state/sessions.json; the bug runner with workflows on); the main runner stays default (Opus 5.5, xhigh). The maintainer then asked about opusplan for them: tested, a headless `--permission-mode auto` session with `--model opusplan` runs only Sonnet 5.5 (Opus only in plan mode, which the runners never enter). Read sessions.json for the current models, not this note.

**How to apply:** save usage by other means: short sessions, lean builds, the pipelined runner ([[usage-conservative]]), not by a cheaper model. The runner prompt and the build workflow in ~/Workspace/pr-watch-tools already say so.
