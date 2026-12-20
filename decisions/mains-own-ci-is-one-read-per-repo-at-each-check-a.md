---
name: mains-own-ci-is-one-read-per-repo-at-each-check-a
date: 2026-10-08
section: how-we-build
state: in force
---

# Main's own CI is one read per repo at each check: a dot before each repo, and a notification when main goes red.

The cards' read asks for the check runs on the default branch's newest commit (bin/mainred/mainci.py), with the ETag
of the last answer. So an unchanged main costs no rate. The cards keep it as "mainCi" (green, red, running), the
failing check and its page, and "red since" kept across checks until main is green. On the Repos list a dot before
each name shows it (~/.pr-watch-dev/mockups/specs/main-ci-dot-accepted.png, ui/cidot/). Dim green means passed, red with a halo failed, blue
running, a grey ring not read yet or no checks. Its hover (a tap on a phone) says what it means. A click on a red dot
opens the failing check. On a green or blue dot it opens the checks page of the commit main was read on (mainci keeps
its full sha). Two notifications, by the Notifications switch (bin/mainred/): "storage: main went red" (the check, the
time) and "storage: main is green again" (how long it was red). Only a settled state counts. There is none for
running, grey, a read that failed, main's first sight or a run again that fails again.
Why: on 2026-10-08, the maintainer chose main's CI (option B). On 2026-10-09, they dropped the second-screen page to keep only main's build status, since recent activity lived on the main page. That page, its log of what moved and its visits went with it.
A green or blue dot opens its commit's checks. On 2026-10-12, the maintainer asked to make the blue dot clickable to view running checks.

Then (2026-12-18, the dev chat added this from the topic github-calls-of-a-quiet-check): the runs of main come in the repo's one
query at each check, from the ref `main`, and nothing is kept by commit. A kept answer for an unchanged commit hid every
later run on it: a job run again, a nightly run, a second workflow. The newest attempt of each job counts, by its app,
workflow and name. A repo or part not read keeps the last state with its error, as before. The separate
read of main's tip is gone.
