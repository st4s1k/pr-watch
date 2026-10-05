# A session that dies says why; a private one never mentions a claim or lock

The maintainer: "check error log claim lock came off or something". Errors: "billing PR 65: background review failed:
the session ended before its pass did", fix line "Its claim and lock came off; ...". It was a My PRs private review
(asked 10:54:16, started 11:00:14 after the PR 62 private review, ended 11:00:42; the app had auto-updated at 10:55:51;
PR 61's and 62's private sessions were still open for questions in the same billing checkout). No transcript was
written for it (claude never got going) and tmux kept nothing, so the cause cannot be told.

Fix:
- Wording: a private review's failure says "private review" and never "claim" or "lock" ("Nothing was posted on
  GitHub. Review now on its My PRs card starts it again.").
- Say why a session ended: the tmux session runs with `remain-on-exit on`; when the pane is dead, settle() captures
  its last 40 lines (tmux capture-pane -p -S -40) and its exit status (#{pane_dead_status}) into the error's detail
  and <state_dir>/background/<name>/last-screen.txt, then kills it. The Errors panel shows the last lines.
- Private reviews of different PRs in one repo do not share one working folder while sessions are open in it: each
  private review works in its own worktree of the repo's copy (checkouts/<repo>/.worktrees/<pr> or similar), removed
  when its session closes; background reviews keep today's folder.
- A pass started right after an app update uses the new app's paths (check that start() resolves tool paths after
  the swap, not from a cached value of the old process).
- Tests (fake claude that exits 1 with "boom" on its screen): the error's detail holds "boom" and the exit status;
  a private review's error has no "claim"/"lock"; two private reviews in one repo get two folders; the folder is
  removed at close.

## Also seen 2026-10-01 (moved up the queue)
- Three passes were declared dead at the first time-keeper tick after their start: billing#65 private (11:00:14 →
  11:00:42), billing#61 private (11:28:07 → 11:28:42), orders#142 (11:49:54 → 11:51:01). Earlier private reviews
  (#61 10:36, #62 10:54) lived. The last-screen capture above is what will show why; also log, at each "died", what
  `alive()` asked (server/socket, the exact name) and what `tmux ls` on each server listed.
- orders#142: v1.32.2 (pr-watch's own tmux server, `tmux -L pr-watch`) was installed at 11:50:19, 25 s after that pass
  started on the default server; the new code did not find it and ended it. An update must never end a running pass:
  `alive()` looks on both servers while sessions from an older version may exist, and a pass found on the old server
  is left to finish (and closed there when its time is up), never declared dead.
- Tests: a session on the default server with the new code → alive, not dead; a session started by the dashboard
  (Review now) and checked by the timer → alive (both use the same server and name).
