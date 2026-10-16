---
name: fix-own-breakage
description: "when something I started (cloud builds, runners, scripts) is failing, say it first and fix it at once; never wait to be asked"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 85577b84-bda2-4f15-90bd-ea4cb2a7766b
  modified: 2026-10-16T12:37:23.559Z
---

When work I set up is failing (a runner's cloud start erroring, a build not landing), I say so first thing in my next
reply and fix it, without asking whether to. After starting background or cloud work I watch it until it lands.

**Why:** 2026-10-16: the tools runner's cloud start failed six times ("--cloud requires an interactive terminal") and
built on the Mac instead, past the usage gate, while the maintainer thought the cloud was making progress. The
maintainer: "you've been sitting on the information that nothing is building in the cloud", "self-improvement and
self-correction is not a part of you?"

**How to apply:** any failure line in a status report: lead with it, then fix (small tools fix: build it here, see
[[build-small-tools-here]]). Anything launched: set a watch (Monitor or background poll) and report when it lands or
fails. Related: [[suggest-improvements]], [[automate-repeats]].
