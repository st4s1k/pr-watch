---
name: pr-watch-is-free-and-open-source-its-installers
date: 2026-10-29
section: how-we-build
state: in force
---

# PR Watch is free and open source; its installers are not signed with paid certificates (2026-10-29).

No Windows
code-signing certificate and no paid Apple developer membership. The Windows installer is unsigned, and the Mac app
is signed ad hoc, as bin/build-app.sh does without an identity. Trust comes from the code being open. Each release
lists a SHA-256 checksum per file. Updates are still signed, with PR Watch's own free updater key (Tauri's updater
checks it), so an update cannot be swapped on the way. The README and each release say how to open it the first
time. On Windows, it is "More info", then "Run anyway". On the Mac, it is System Settings › Privacy & Security ›
"Open Anyway". On Linux, nothing. A free signing service for open source (such as the SignPath Foundation's) may come
later, never a paid one.

Why: the maintainer, 2026-10-29: "yeah, it's an open source free app, I'm not paying for a certificate, if someone
doesn't trust my app, they can read my code".

Then (2026-12-17): updates carry no key of ours. The app takes them from PR Watch's GitHub releases over https and checks the SHA-256 that the release lists. The earlier plan relied on Tauri's updater, which is gone. A key of our own would only add cover for a taken-over GitHub account, and that is not worth its upkeep here.
