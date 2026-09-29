#!/usr/bin/env python3
"""Follows log files for a session's Monitor, from where that session last stopped reading.

Usage: follow.py <offsets-file> resume|from <path>=<offset> [<path>=<offset> ...]

  resume  start each file at the offset saved in <offsets-file> (a re-arm by the same session: the lines
          written while its Monitor was down are printed, not lost); files with no saved offset start at the
          given offset
  from    start at the given offsets (a session that just took the watch: the list of waiting PRs covers what
          came before)

Prints every new complete, non-blank line, flushes, and saves how far it read after each batch. A file that
shrank was rotated or truncated: it is read again from the start. Polls every 0.5 s. `tail -n 0 -F` started
at the end of the file, so a line written between taking the watch and starting tail was lost.
"""
import json
import os
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def load(path):
    try:
        with open(path) as saved:
            return {name: int(offset) for name, offset in json.load(saved).items()}
    except (OSError, ValueError, AttributeError):
        return {}


def save(path, offsets):
    tmp = f"{path}.tmp.{os.getpid()}"
    with open(tmp, "w") as out:
        json.dump(offsets, out)
    os.replace(tmp, path)


def main():
    offsets_file, mode, specs = sys.argv[1], sys.argv[2], sys.argv[3:]
    os.makedirs(os.path.dirname(offsets_file) or ".", exist_ok=True)
    saved = load(offsets_file) if mode == "resume" else {}
    offsets = {}
    for spec in specs:
        path, _, given = spec.rpartition("=")
        offsets[path] = saved.get(path, int(given or 0))
    save(offsets_file, offsets)
    while True:
        moved = False
        for path in offsets:
            try:
                size = os.path.getsize(path)
            except OSError:
                continue
            if size < offsets[path]:
                offsets[path] = 0                       # rotated or truncated
            if size == offsets[path]:
                continue
            with open(path, "rb") as log:
                log.seek(offsets[path])
                chunk = log.read(size - offsets[path])
            complete = chunk[:chunk.rfind(b"\n") + 1]   # never print half a line
            if not complete:
                continue
            for line in complete.decode("utf-8", "replace").splitlines():
                if line.strip():
                    print(line, flush=True)
            offsets[path] += len(complete)
            moved = True
        if moved:
            save(offsets_file, offsets)
        time.sleep(0.5)


if __name__ == "__main__":
    try:
        main()
    except (KeyboardInterrupt, BrokenPipeError):
        pass
