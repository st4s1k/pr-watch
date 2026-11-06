"""Every path PR Watch writes in its state folder: its owner (the code that writes it) and its lifetime."""
import fnmatch
import os

LIFETIMES = {
    "log": "rotated daily into archive/ (bin/logs/)",
    "archive": "goes after keep_logs_days",
    "capped": "keeps itself to a size",
    "pr": "until its PR is merged or closed",
    "mark": "a lock, pid or mark: one small file",
    "kept": "for good, one per install (or per repo)",
    "session": "until its session ends",
    "update": "until its update ends",
    "unbounded": "no end yet (a known leak)",
}

LOGS = "bin/logs/"
SKILLS = "bin/skillsync.py"
TABLE = [
    # (pattern relative to the state folder, "/" between folders, fnmatch per segment; owner; lifetime)
    ("actions.log", "bin/core/log.py", "log"),
    ("events.log", "bin/core/log.py", "log"),
    ("sessions.log", "bin/reviews/history.py", "log"),
    ("settings.log", "bin/core/log.py", "log"),
    ("state-machine.log", "bin/core/log.py", "log"),
    ("errors.log", "bin/errors/", "capped"),
    ("errors.log.1", "bin/errors/", "capped"),
    ("errors-history.log", "bin/errors/", "log"),
    ("errors-history.log.1", "bin/errors/", "capped"),
    ("rebase-now.log", "bin/rebase/now.py", "log"),
    ("archive/*", LOGS, "archive"),
    ("config.json", "bin/settings/", "kept"),
    ("ui.json", "dashboard/looks.py", "kept"),
    ("pr-watch.db*", "rust/core/", "kept"),                  # prw-core's store opens it (DECISIONS.md)
    ("logs/*.log", "rust/core/", "log"),                    # prw-core's log: one line per event, today only
    ("logs/archive/*", "rust/core/", "archive"),
    ("*.lock", "bin/core/files.py", "mark"),
    ("*.broken", "bin/core/files.py", "mark"),
    ("config.json.bak", "bin/settings/save.py", "mark"),
    ("config.dry-run.json", "dashboard/server.py", "mark"),
    (".scripts-gone", "bin/errors/model.py", "mark"),
    (".pr-watchd.*", "bin/pr-watchd.py", "mark"),
    (".dashboard-pids", "dashboard/server.py", "mark"),
    (".dashboard.json", "bin/core/pagelink.py", "mark"),
    (".release-etag", "bin/updates/", "mark"),
    (".reported.json", "bin/pr-watchd.py", "kept"),
    (".update-*", "bin/updates/", "update"),
    ("background/review-*", "bin/reviews/", "pr"),
    ("background/pr-watch-*", "bin/reviews/", "pr"),
    ("background/*.json", "bin/reviews/", "kept"),
    ("background/freed*", "bin/reviews/", "kept"),
    ("background/start-step", "bin/reviews/", "kept"),
    ("background/*.lock", "bin/core/files.py", "mark"),
    ("jobs/*", "bin/reviews/", "session"),
    ("app-old/*", "bin/reviews/jobfiles.py", "kept"),
    ("support/*", "bin/prwatch.py", "kept"),
    ("after.json", "bin/waits/", "kept"),
    ("phone.json", "bin/phone/phone.py", "kept"),
    ("answerclock.json", "bin/answerclock.py", "kept"),
    ("at-once.json", "bin/prwatch.py", "kept"),
    ("authors.json", "bin/cards/", "kept"),
    ("autofix.json", "bin/myprs/", "kept"),
    ("automerge/*", "bin/automerge/record.py", "kept"),
    ("branchhold.json", "bin/branchhold/", "kept"),
    ("check-steps.json", "bin/checksteps/", "kept"),
    ("checksessions.json", "bin/checksession/", "kept"),
    ("conflictsessions.json", "bin/conflictsession/", "kept"),
    ("presets.json", "dashboard/server.py", "kept"),
    ("claimwait.json", "bin/devsession/", "kept"),
    ("clashes.json", "bin/ownerclash.py", "kept"),
    ("conflicts/*", "bin/rebasetell.py", "kept"),
    ("dashboard-cards.json", "bin/cardread.py", "kept"),
    ("dashboard.out", "bin/prwatch.py", "unbounded"),
    ("pr-watchd.out", "bin/prwatch.py", "unbounded"),
    ("devstarts.json", "bin/devstart.py", "kept"),
    ("docker/*", "bin/core/dockerenv.py", "kept"),
    ("docker-bin/*", "bin/core/dockerenv.py", "kept"),
    ("failing-checks/*", "bin/failingchecks/", "kept"),
    ("fixmove-seen.json", "bin/fixmove.py", "kept"),
    ("fixmove-told.json", "bin/fixmove.py", "kept"),
    ("fixpush.json", "bin/fixpush/", "kept"),
    ("handed/*", "bin/handed/store.py", "kept"),
    ("health.json", "bin/healthctl.py", "kept"),
    ("heard.json", "bin/threadhint.py", "kept"),
    ("instructions/*", "bin/tickets/", "kept"),
    ("locks-left.json", "bin/locksleft.py", "kept"),
    ("looked-repos.json", "rust/features/reviews/", "kept"),
    ("main-ci.json", "bin/mainred/", "kept"),
    ("merged/*", "bin/merged/read.py", "kept"),
    ("myprs/*", "bin/myprs/", "kept"),
    ("needsyou.json", "bin/needsyou.py", "kept"),
    ("oldstate.json", "bin/oldstate/", "kept"),
    ("paused.json", "bin/netpause/", "kept"),
    ("rebase/*", "bin/rebase/", "kept"),
    ("refs.json", "bin/refs/", "kept"),
    ("review/*", "bin/reviews/", "kept"),
    ("review-count.json", "bin/prwatch.py", "kept"),
    ("reviewask/*", "bin/reviewask/", "kept"),
    ("session-now.json", "bin/devsession/", "kept"),
    ("sessionnames.json", "bin/sessions/", "kept"),
    ("sessions/*", "bin/sessions/", "kept"),
    ("settle.json", "bin/settle/", "kept"),
    ("skill-clashes.json", "bin/skillclash.py", "kept"),
    ("skills/*", SKILLS, "kept"),
    ("skills-base/*", SKILLS, "kept"),
    ("states/*", "bin/core/statemachine.py", "kept"),
    ("talk.json", "bin/thread/", "kept"),
    ("team-comments/*", "bin/teamcomments/", "kept"),
    ("tell.json", "bin/devtell.py", "kept"),
    ("tell-unknown.json", "bin/reviews/", "kept"),
    ("ticketroots.json", "bin/tickets/", "kept"),
    ("ticketsessions.json", "bin/ticketsession.py", "kept"),
    ("tidied-repos.json", "rust/features/reviews/", "kept"),
    ("update.json", "bin/updatestep.py", "kept"),
    ("usage/*", "bin/planusage/", "kept"),
    ("waits.json", "bin/waits/", "kept"),
    ("watch-owner.json", "bin/watch-prs.py", "kept"),
    ("macwait/*", "bin/guard/", "mark"),
    ("machold/*", "bin/guard/", "mark"),
    # the known leaks: each is a bug to fix (a lifetime for it), then the line goes
    ("watcher-stuck-*.txt", "bin/stuckwatch/", "unbounded"),
    ("backups/*", "bin/setup.py", "unbounded"),
    ("checkouts/*", "bin/ticketstart.py", "unbounded"),
    ("gh-etags/*", "bin/core/ghreads.py", "unbounded"),
    ("launch-settings/*", "bin/core/launchsettings.py", "unbounded"),
    ("chats/*", "bin/newticket/", "unbounded"),
    ("newticket/*", "bin/newticket/", "unbounded"),
    ("devgrants/*", "bin/handgrants.py", "unbounded"),
    ("sessionmodes/*", "bin/core/ownmodes.py", "unbounded"),
    ("refs-reads/*", "bin/refs/", "unbounded"),
    ("self-review/*", "bin/selfreview.py", "unbounded"),
    ("runs/*", "bin/reviews/", "unbounded"),
    ("tickets/*", "bin/ticketstart.py", "unbounded"),
    ("claims/*", "bin/prwatch.py", "unbounded"),
    ("exports/*", "bin/activity/", "unbounded"),
    ("channels/*", SKILLS, "unbounded"),
    ("skill-edits/*", "bin/updates/editedskills.py", "unbounded"),
]


def matches(pattern, parts):
    """Whether the first segments of a path (a list) match the pattern, one fnmatch per segment."""
    want = pattern.split("/")
    return len(parts) >= len(want) and all(fnmatch.fnmatchcase(p, w) for p, w in zip(parts, want))


def covered(relpath):
    """The path, or one of its parent folders, matches a rule with the same number of "/"."""
    parts = relpath.split("/")
    return any(matches(pattern, parts) for pattern, _owner, _lifetime in TABLE)


def unlisted(state_dir):
    """The files under the state folder (relative paths, sorted) that no rule covers."""
    found = []
    for folder, _dirs, names in os.walk(state_dir):
        for name in names:
            rel = os.path.relpath(os.path.join(folder, name), state_dir)
            if not covered(rel):
                found.append(rel)
    return sorted(found)
