---
name: the-rust-plans-last-calls
date: 2026-10-30
section: how-we-build
state: in force
---

# The Rust plan's last calls (2026-10-30).

(1) Four new crates are reqwest with rustls (Jira and the usage read over
HTTPS). The other three are chrono (local time, for the working hours and the reminders), qrcode (the phone's code)
and sha2 (an update's SHA-256). On crates.io that day: reqwest 853 M downloads, rustls 1.06 B, chrono 928 M, sha2 1.14
B. qrcode has 24 M, with no release since July 2024 (a finished crate, because QR codes do not change). jiff was set
aside because it is younger, still 0.2. (2) At the switch, your open PRs' heads count as reviewed. prw starts with its
empty db and does not review them again. The maintainer reviews one by hand if needed. (3) Setup's Import is not
ported. It copied, at the first setup, the config.json of another copy running from a git checkout on the same Mac.
prw reads the same config.json in the same folder, and a new user has no other copy. Why: on 2026-10-30, the maintainer approved the crate split, said they could review open heads manually if needed, and dropped Import.
