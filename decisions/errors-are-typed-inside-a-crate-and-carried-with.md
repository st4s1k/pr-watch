---
name: errors-are-typed-inside-a-crate-and-carried-with
date: 2026-11-13
section: how-we-build
state: in force
---

# Errors are typed inside a crate and carried with context at the edge: thiserror and anyhow (2026-11-13).

Each
crate of the app and the devboard has one `Error` enum made with thiserror, for the errors a caller acts on. The enum
uses `#[from]` for the causes it wraps. The edges use anyhow with `.context("what was being done")`: `main`, serve
handlers, `prw` words and devboard commands. No `Result<_, String>` in new or moved code; a caller never tests an
error's words. New and moved code follow it now; Refactor items convert crate by crate, and the guard count of string
errors only goes down. Why: neither crate was used, no error type existed, and 806 functions returned a `String` as
their error (445 in crates/, 361 in the devboard). So a cause was lost and callers matched words. The usual Rust
split, a tested design. The maintainer, 03:14: "should we use anyhow or thiserror, or even a combination of both?",
then 03:15 picked "Both, by layer" and "New and moved code, plus Refactor items" (topic error-crates).
Then (2026-11-14 02:37): the app's edges keep typed errors and `Failure`, with today's one-line words and exit codes.
Only the devboard uses anyhow. A crate's errors split by concern, one enum per part of the crate, so a caller matches
only what that part can do. Core's 77 variants from about 20 modules split first. The 7 lines that show only a bare
cause get the step that failed. Why: with anyhow, `prw send s9 hi` printed "prw: sending to s9" and lost the reason.
`Client::send` can fail 5 ways but its type said 77. The maintainer, 02:36, "Typed only", "Yes" to the 7 lines, and
"the split should be reasonable and logical, the specific part/layer/concern of the app has its own errors, single
responsibility principle applies" (topic errors-edges).
