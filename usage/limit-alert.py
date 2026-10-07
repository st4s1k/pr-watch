#!/usr/bin/python3
"""limit-alert.py: one macOS notification when the week's Claude limit really blocks (the maintainer, 2026-10-07:
"notify me when usage runs out"). Every 5 min it reads the live usage (usage.py's address, Claude Code's own login)
and the runners' log; it notifies once and ends when the week is locked (seven_day.locked_reason set) or a runner
session logs a usage limit. The week showing 100 % alone does not count: it kept working at 100 %."""
import json, os, re, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
LOG = os.path.join(os.path.dirname(HERE), "state", "queue.log")
LIMITED = re.compile(r"usage limit|hit your .*limit|limit reached", re.I)
src = open(os.path.join(HERE, "usage.py")).read()
code = re.search(r"def fetch\(\):.*?(?=\ndef )", src, re.S).group(0).replace(
    "data = json.load(urllib.request.urlopen(request, timeout=15))",
    "data = json.load(urllib.request.urlopen(request, timeout=15)); return data")
ns = {}
exec("import json\n" + code, ns)


def notify(text):
    subprocess.run(["osascript", "-e", f'display notification "{text}" with title "Claude usage" sound name "Glass"'])
    with open(LOG, "a") as out:
        out.write(time.strftime("%Y-%m-%d %H:%M") + f" usage alert: {text}\n")


start = os.path.getsize(LOG)
while True:
    why = ""
    try:
        week = (ns["fetch"]() or {}).get("seven_day") or {}
        if week.get("locked_reason"):
            why = f"the week's limit is reached ({week['locked_reason']}); press Full reset to go on"
    except Exception:
        pass
    with open(LOG, errors="replace") as log:
        log.seek(start)
        new = log.read()
        start += len(new.encode())
    if not why and LIMITED.search(new):
        why = "a runner session hit the usage limit; press Full reset to go on"
    if why:
        notify(why)
        sys.exit(0)
    time.sleep(300)
