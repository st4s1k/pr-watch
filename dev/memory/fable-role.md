---
name: fable-role
description: "Fable only plans, orchestrates and decides; never implements or researches (digs, builds, searches go to Opus or Sonnet)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: d79d0bdf-16e8-41ee-b14f-0e414218a399
  modified: 2026-11-16T14:14:59.754Z
---

Fable 5.2 is for planning, orchestrating and deciding. It never implements and never researches: digs, investigations, searches, reviews of files and builds go to Opus or Sonnet, however hard.

**Why:** the maintainer, 2026-11-16 16:14, after a Fable dig on fix-stuck-5108 was stopped for usage: "fable is supposed to be a planner, an orchestrator, a decision maker, not an implementor or researcher".

**How to apply:** before every Agent call, Fable only for a plan, a decision or an orchestrator that hands work out. The model-picker skill's rule 2 says the same. This replaces "Fable for the hard work (digs, reviews, max-effort topics)" in [[usage]]. See [[machine-and-tools]].
