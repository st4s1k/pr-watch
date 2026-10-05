#!/usr/bin/python3
"""Git merge driver for pr-watch's tests/architecture.json (the ratchet: counts that only go down, raised on purpose
with --raise) when the two runners' items meet: ratchet-merge.py %O %A %B. Each number is a count (lines of a file,
bytes, starts), so both sides' changes add up: ours + theirs - base; a key one side added or removed follows that
side. The result goes to %A, keys sorted as the tests write them."""
import json
import sys


def merge(b, o, t):
    if isinstance(o, dict) or isinstance(t, dict):
        b, o, t = (x if isinstance(x, dict) else {} for x in (b, o, t))
        out = {}
        for k in sorted(set(o) | set(t)):
            if k not in t and k in b and o.get(k) == b.get(k):
                continue                                   # theirs removed it, ours left it as it was
            if k not in o and k in b and t.get(k) == b.get(k):
                continue
            out[k] = merge(b.get(k), o.get(k), t.get(k)) if k in o and k in t else (o[k] if k in o else t[k])
        return out
    if isinstance(o, (int, float)) and isinstance(t, (int, float)):
        return o + t - b if isinstance(b, (int, float)) else max(o, t)
    return o if t == b else t


base, ours, theirs = (json.load(open(p)) for p in sys.argv[1:4])
json.dump(merge(base, ours, theirs), open(sys.argv[2], "w"), indent=2, sort_keys=True)
open(sys.argv[2], "a").write("\n")
