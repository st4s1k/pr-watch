---
name: cloud-group
description: "cloud builds sit in the claude.ai sidebar group \"pr-watch-cloud\"; claude --cloud cannot file them there itself"
metadata:
  node_type: memory
  type: reference
  originSessionId: fa61b480-18f6-4cfa-8aba-05e977707973
  modified: 2026-10-16T13:41:02.986Z
---

The maintainer made a claude.ai sidebar group "pr-watch-cloud" (2026-10-16) for the cloud item builds
(cloud-item.sh). `claude --cloud` has no group option, so new sessions land outside it; the maintainer files them.
After a landing, say which sessions are done so they can be archived. See [[cloud-credits-unusable]].
