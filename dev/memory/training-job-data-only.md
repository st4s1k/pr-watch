---
name: training-job-data-only
description: "Only the paid job's data must never train a model; pr-watch data may go to a free tier that trains; cloud sessions = dev runners' pr-watch builds only"
metadata:
  node_type: memory
  type: feedback
  originSessionId: f39bb054-595d-48fd-8c73-288725a61d7c
  modified: 2026-11-24T19:04:07.224Z
---

Privacy rule guards the paid job's data, not pr-watch: pr-watch code + runner prompts may go to a service that trains (e.g. Gemini API free tier).
Why: 2026-11-24 choosing free Gemini API tier for runners: "I don't want to train on my work data, job's work, not my pet project's data".
How: a training source (Gemini free tier) gets pr-watch work only; keep job ticket text, job repos, job PR content out of its prompts. Telemetry switches stay off. Related: [[source-order]], [[job-first]].
Cloud sessions (claude --cloud) run only dev runners' builds on pr-watch's own repo; PR Watch's own sessions + ~/.pr-watch never go there (company data; 2026-11-26 "remote session only for pr watch dev sessions, pr watch has company data").
