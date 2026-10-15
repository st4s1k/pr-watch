#!/usr/bin/python3
"""buildcost.py [since]: each runner build session's own time and cost, for comparing builds (the workflows trial,
2026-10-07: the maintainer, "keep an eye on those workflows, tell me how they perform"). Never queue.log's "M units
since": that counts every session on the Mac at once. A build's own cost is its transcript
(Claude Code's folder of the clone's sessions, ~/.claude/projects/<the clone's path>/<sid>.jsonl, the sid in
sessions/<answer>.sid) plus its
subagents' and workflow agents' (<sid>/**/*.jsonl), in usage.py's units; its time from its first reply to its last.

    usage/buildcost.py 20261007-0148    the build sessions whose answer file starts at or after that stamp
"""
import glob, json, os, sys, datetime
T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))   # the tools root: <clone>/dev
sys.path.insert(0, os.path.join(T, "usage"))
sys.path.insert(0, os.path.join(T, "runner"))
import usage as U
import paths
P = paths.claude_project()                                         # the build sessions run in the clone
since = sys.argv[1] if len(sys.argv) > 1 else "20261006"
rows = []
for sidf in sorted(glob.glob(os.path.join(T, "sessions", "*-build.txt.sid"))):
    base = sidf[:-4]
    if os.path.basename(base)[:8] < since[:8] or os.path.basename(base) < since: continue
    sids = [l.strip() for l in open(sidf) if l.strip()]
    sid = sids[-1]
    main = os.path.join(P, sid + ".jsonl")
    if not os.path.exists(main): continue
    r = U.replies(main)
    subs = glob.glob(os.path.join(P, sid, "**", "*.jsonl"), recursive=True)
    sr = [x for f in subs for x in U.replies(f)]
    how = open(base + ".how").read().splitlines() if os.path.exists(base + ".how") else ["?", "?"]
    # a build after plan sessions or failed builds counts them too: its .how names them (4th line the plan sessions'
    # answer files, 5th the failed builds'; runner/ts/session.ts)
    for name in " ".join(how[3:5]).split():
        other = os.path.join(T, "sessions", os.path.basename(name) + ".sid")
        if not os.path.exists(other): continue
        osid = [l.strip() for l in open(other) if l.strip()][-1]
        om = os.path.join(P, osid + ".jsonl")
        osubs = glob.glob(os.path.join(P, osid, "**", "*.jsonl"), recursive=True)
        if os.path.exists(om): r = r + U.replies(om)
        subs = subs + osubs
        sr = sr + [x for f in osubs for x in U.replies(f)]
    times = sorted(t for t, _, _ in r + sr)
    t0 = datetime.datetime.fromisoformat(times[0].replace("Z", "+00:00")); t1 = datetime.datetime.fromisoformat(times[-1].replace("Z", "+00:00"))
    try: ans = (open(base).read().strip().splitlines() or ["(no answer)"])[-1]
    except OSError: ans = "(running)"
    title = ans.split(" ", 2)[2][:60] if ans.startswith("READY") else ans[:60]
    rows.append((os.path.basename(base)[:15], how[1] if len(how) > 1 else "?", how[0], round((t1 - t0).total_seconds() / 60),
                 round(sum(u for _, u, _ in r) / 1e6, 2), round(sum(u for _, u, _ in sr) / 1e6, 2), len(subs), title))
for row in rows:
    print("%s %-6s %-36s %3d min  main %5.2f M  sub %5.2f M (%d files)  %s" % row)
