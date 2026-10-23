---
name: dev-agents-sonnet
description: "the dev chat's agents run on Sonnet (model set on a general-purpose agent, never a fork); Opus only for design debates and hard bugs"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 05594dfd-33c3-4ce3-ac14-0dc36daa50a3
  modified: 2026-10-23T21:58:14.378Z
---

The dev chat's agents: Sonnet, high (small edits medium), via a general-purpose agent with `model: sonnet`. Opus only for design debates (critic and rival forks) and hard bugs.

**Why:** this chat's 94 Opus agents (mostly queue edits) took 8.4 % of the week of 2026-10-19; the maintainer, 2026-10-24: "Sonnet, Opus for hard ones". A fork always runs on this chat's model (Opus), so a fork is not the cheap way.

**How to apply:** before spawning, pick from dev/specs/model-effort-tree.md (rows "Dev chat's agents"); queue bookkeeping goes to a Sonnet agent, not a fork. Related: [[one-job-per-session]], [[model-effort-tree]], [[adversarial-debate]].
