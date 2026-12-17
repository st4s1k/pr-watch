---
name: training-job-data-only
description: "Company data must never train a model; pr-watch data may go to a free tier that trains; cloud sessions = dev runners' pr-watch builds only"
metadata:
  node_type: memory
  type: feedback
---

Privacy rule guards company data, not pr-watch: pr-watch code + runner prompts may go to a service that trains (e.g. Gemini API free tier).
Why: 2026-11-24, picking the free Gemini API tier for runners: no training on work data; pr-watch's data may be trained on.
How: a training source (Gemini free tier) gets pr-watch work only; keep job ticket text, job repos, job PR content out of its prompts. Telemetry switches stay off. Related: [[source-order]], [[job-first]].
Cloud sessions (claude --cloud) run only dev runners' builds on pr-watch's own repo; PR Watch's own sessions + ~/.pr-watch never go there (company data; 2026-11-26).
