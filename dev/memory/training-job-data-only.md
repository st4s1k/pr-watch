---
name: training-job-data-only
description: "Only the paid job's data must never train a model; pr-watch's own data may go to a free tier that trains"
metadata:
  node_type: memory
  type: feedback
  originSessionId: f39bb054-595d-48fd-8c73-288725a61d7c
  modified: 2026-11-24T19:04:07.224Z
---

The privacy rule guards the paid job's data, not pr-watch. pr-watch's code and runner prompts may go to a service that trains on them, such as the Gemini API free tier.

**Why:** the maintainer, 2026-11-24, choosing the free Gemini API tier for the runners: "I don't want to train on my work data, job's work, not my pet project's data".

**How to apply:** a source that trains (Gemini free tier) gets pr-watch work only. Keep job ticket text, job repos and job PR content out of its prompts. Telemetry switches stay off as before. Related: [[source-order]], [[job-first]].

Cloud sessions (claude --cloud) run only the dev runners' builds on pr-watch's own repo. PR Watch's own sessions and ~/.pr-watch never go there, since they hold company data (the maintainer, 2026-11-26: "remote session only for pr watch dev sessions, pr watch has company data").
