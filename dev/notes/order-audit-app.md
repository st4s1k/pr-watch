# Order audit: the PR Watch app (2026-10-27)

Read only. No tests run. Sharpest first. "Covered" names the state-machine step (dev/specs/state-machine.md) or the
move-out (ARCHITECTURE.md, "Where each file goes") that already fixes it.

## The list

1. **"Is it running" is answered four ways.**
   - Example: about 30 places trust the kept word `state == "started"` (fixsession.py:67, takeover.py:188,
     neededtell.py:25, devend.py:68). Some also ask tmux (devstart.py:388, chatstart.py:158). Five copies of
     "is this process alive" disagree: rebase/now.py:44 and reviews/frozen.py:112 say a PermissionError means dead;
     guard/macwait.py:29 and health/sessionlist.py:89 say alive; reviews/passloop.py:72 uses ps and skips zombies.
     DECISIONS (line 3772) already sets the rule: kill -0, the same ps start time, not exiting.
   - Owner: one `alive(record)` in core, built to that decision, called by every reader.
   - Covered: starts.json by steps 3 and 4 ("gone after two checks"). devstarts.json, chats and the review pid
     checks: nothing.
   - Size M.
   - Bug: a fix session says "started" with no process, so takeover and the push wait on a dead session. A dead
     review pass can look alive on one screen and gone on another.

2. **Five places start a Claude session in tmux, and their setup has drifted apart.**
   - Example: devhands.py:267 (fix, ticket and chat sessions) and ticketmine.py:75 skip `sessionenv.pairs`. So they
     get no `GH_BROWSER=true` and no `PR_WATCH_CONFIG`. background.py:423 (reopen) and threadreview.py:192 skip
     `remain-on-exit`. reviews/launch.py:125 has everything.
   - Owner: one `sessions.launch(kind, …)` in the sessions plugin. Each kind gives only its tools and prompt.
   - Covered: nothing. Step 5 adds new names, not one launcher.
   - Size M.
   - Bug: a ticket session's `gh … --web` opens a page on your screen. A test install's ticket session reads the
     real ~/.pr-watch. When a reopened window dies, nobody can tell how it ended.

3. **Three ways to send a message to a session, each with its own delivery rules.**
   - Example: ticketsend.py:84 has a once-mark, a retry and a fallback that types into the window.
     reporttell.py:67 and Build it (ticketsend.py:91) use one bare messenger send. pausepass.py:296 and
     devend.py:151 type straight into the window. devtell.py:40 checks delivery on its own (DELIVERY 120 s).
   - Owner: `ticketsend.tell` becomes the only door (sessions plugin). Every caller passes a mark.
   - Covered: partly by step 5 (no orders mid-session means fewer sends). The plumbing: nothing.
   - Size M.
   - Bug: a message lands twice, or never, depending on which path sent it (the answer that arrived three times,
     2026-10-16).

4. **The "ready" line is worked out twice in the browser, with different rules.**
   - Example: the card uses readyfold.js:56 (`readyFold.closed`, minecard.js:26). It counts handed changes,
     refused merges and the approval. The panel list uses mineready.js:37 (`mineReady.row`, index.html:2335). It
     counts only ready.py's points. ready.py says it is the one source for both.
   - Owner: bin/myprs/ready.py gives the finished line. The browser only shows it.
   - Covered: nothing. The spec's "One source" covers state names, not this line.
   - Size S.
   - Bug: with only a handed change open, the card says "Not ready · 1 left" while the panel says "ready".

5. **One switch has two to four names, and its help text lives in two places.**
   - Example: `auto_rebase.on` is "Auto-rebase" (settings/switches.py:20) and "Rebase when main moves"
     (ui/automation/automation.js). `auto_fix.on` is "Enable Auto-fix" and "Fix". `auto_merge.on` is "Merge" and
     "Merge when approved". `investigate_checks` is "Investigate failing checks" (settings/rulecheck.py:20),
     "investigate failing checks" (settings/rules.py:30), "Look into failing checks" (automation.js) and
     "Look into checks." (toursettings.js:52). The help is in both settings/switchhelp.py:23 and automation.js.
   - Owner: one switch table in bin/settings/ (key, name, help on, help off). The page, the panel, settings.log and
     the tour read it.
   - Covered: nothing.
   - Size M.
   - Bug: you turn on "Fix", but the card and the log say "Auto-fix". Help text gets fixed in one place and stays
     wrong in the other.

6. **"Why a pass waits" is kept in five files.**
   - Example: background/usageheld.json (reviews/usagehold.py:17), usage/waits.json and held.json
     (planusage/hold.py:24), the plan-limit hold (planlimit.py), the network pause (netpause), and "paused" in
     background/sessions.json (pausepass.py:27).
   - Owner: one "held" record per pass, with a reason (limit, network, hours, pause) and an end time, in reviews.
   - Covered: the spec's "Paused, from any state" rule, for ticket sessions only. Review passes: nothing.
   - Size L.
   - Bug: two holds end at different times. A pass starts while another file still holds it, or the card names the
     wrong reason.

7. **Who owns a PR's or ticket's session is kept in six files.**
   - Example: tickets/starts.json (story session), devstarts.json (fix session, devstart.py:69),
     ticketsessions.json (ticketsession.py:56), tickets/mysessions.json, tell.json's "told", and
     background/sessions.json. bin/ownerclash.py exists only to catch them disagreeing.
   - Owner: the state machine's owner per state.
   - Covered: steps 5 and 6.
   - Size L.
   - Bug: two sessions both get the findings, or neither does (the API-4664 stalls).

8. **A ticket's step and session state are kept twice.**
   - Example: starts.json "state" plus session.json "step" (tickets/work.py:23), and again in states.json
     (tickets/states.py:19), which shadow.py:1 copies from the first two.
   - Owner: states.json through the door.
   - Covered: steps 3, 4 and 6.
   - Size L.
   - Bug: the card reads one file and the door reads the other.

9. **"How did the session end" is written five times.**
   - Example: devhands.py:112, reviewstop.py:149, devend.py:71, ticketmine.py:86, reviews/turn.py:69. The words
     "its window is gone" are typed out at devend.py:71 and ticketmine.py:86, beside the constant in
     reviews/history.py:38.
   - Owner: `core/tmux.ended(name)`.
   - Covered: nothing.
   - Size S.
   - Bug: one copy checks the old tmux server and another does not. A session left on the old server reads as gone.

10. **Jira's "who am I" is asked in five places, and "my tickets" is searched in two.**
    - Example: setup.py:1248, tickets/left.py:20, tickets/search.py:24, newticket/create.py:108,
      myprs/ticketchange.py:32. The JQL search is in tickets/search.py:23 and myprs/ticketchange.py:31.
    - Owner: `core/jira.me()` (kept once per login) and one search in tickets.
    - Covered: nothing.
    - Size S.
    - Bug: extra Jira calls at every check. Two searches that page differently give two answers.

11. **Files written by hand, not through core/files.**
    - Example: watch-prs.py:191, follow.py:32, reviews/folders.py:151, reviews/stepsfile.py:45. prwatch.py:1335 has
      its own flock for review-count.json.
    - Owner: `core/files.locked` and `write_json`.
    - Covered: wave 3 (the watcher) for watch-prs and follow. The rest: nothing.
    - Size S.
    - Bug: two writers share the same `path + ".tmp"` name and one overwrites the other's half-written file.

12. **Spacing skips the tokens.**
    - Example: about 1,040 raw `padding`, `margin` or `gap` px values in the page's CSS, against 130 uses of
      `var(--space-*)`. One is ui/mytickets/mytickets.css:16 (`margin: 0 0 18px … padding: 14px 0 6px`). DECISIONS
      ("Sizes, colours and spacing come only from shared tokens") includes spacing, but test_architecture checks only
      font sizes and text colours.
    - Owner: dashboard/ui/tokens.css, plus a "spacing only shrinks" count in tests/architecture.json.
    - Covered: nothing (the ux-sweep is parked).
    - Size L to clean, S to freeze.
    - Bug: one card's gaps drift from the next. A spacing change has to touch hundreds of lines.

13. **A switch is a plain true/false in some keys and `{"on": …}` in others.**
    - Example: settings/defaults.py:28 to 45. `auto_approve`, `suggest_conflicts`, `investigate_checks` and
      `notifications` are booleans. `auto_rebase`, `auto_fix`, `auto_push`, `solve_conflicts` and `ask_again` are
      `{"on": …}`. `auto_review` uses `enabled`.
    - Owner: settings, with one shape.
    - Covered: nothing.
    - Size M (old configs need moving). Needs your yes.
    - Bug: every reader has to know which shape a key uses. Code that reads `.on` from a boolean key gets nothing.

14. **The page's refresh list is a hand list of other features' files.**
    - Example: dashboard/watched.py:25 to 52 mixes constants (`cardread.FILE`) with typed names
      ("autofix.json", "background/sessions.json"). reporttell.py:33 and planusage/share.py:73 build the same paths
      by hand.
    - Owner: each plugin's api names the files it owns (its README already lists them). watched.py collects them.
    - Covered: the move-outs, partly.
    - Size S.
    - Bug: rename a file in its owner and the page quietly stops refreshing for it.

15. **Session window prefixes are defined twice, and ownership is read from the name.**
    - Example: ticketmine.py:26 and health/sessionlist.py:32 (`pr-watch+mine-`). devhands.py:38 and
      sessionlist.py:31. background's PREFIX and sessionlist.py:30.
    - Owner: the sessions plugin's name table.
    - Covered: step 5 (the new names).
    - Size S.
    - Bug: change one prefix and health counts a fix session as yours or as a review.

## Quick wins (S, safe, no decision needed)

- One `core/tmux.ended(name)`. Drop the four copies and the typed-out "its window is gone" (entry 9).
- One `alive(pid)` in core, built to DECISIONS line 3772. Point the five copies at it (part of entry 1).
- `core/jira.me()`, kept per login. Use it in the five callers (entry 10).
- Point watch-prs.py:191, follow.py:32, folders.py:151, stepsfile.py:45 and prwatch.py:1335 at core/files (entry 11).
- Make the card and the panel both read one readiness line (entry 4). The rules are already written: no words change.
- Put settings/rulecheck.py's `WORDS` and settings/rules.py's `SWITCH_WORDS` into one table.
- Fill working-hours defaults once. prwatch.py:1393 repeats settings/loading.py:112 and settings/hours.py:60.
- Freeze spacing: count today's raw px in tests/architecture.json and let it only shrink (entry 12).
- Remove stale "Map ›" comments (index.html:654, 1180, 1252; pages.py:73). The button is "Stages".
