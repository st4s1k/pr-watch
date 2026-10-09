"""A conflict pass's view of the merge (conflict-start, bin/conflictstart.py): the conflict hunks of a merged file with
the lines around them, and a long diff cut short."""
CONTEXT = 6                                            # lines kept around each conflict hunk
MAX_PRINT = 400                                        # lines per diff that conflict-start prints at most


def hunks(text):
    """The conflict hunks of a merged file (its <<<<<<< ... >>>>>>> blocks), each with CONTEXT lines around."""
    lines, keep = text.splitlines(), set()
    for index, line in enumerate(lines):
        if line.startswith("<<<<<<<"):
            end = next((n for n in range(index, len(lines)) if lines[n].startswith(">>>>>>>")), len(lines) - 1)
            keep.update(range(max(0, index - CONTEXT), min(len(lines), end + CONTEXT + 1)))
    shown, last = [], None
    for index in sorted(keep):
        if last is not None and index != last + 1:
            shown.append("...")
        shown.append(f"{index + 1:>5}  {lines[index]}")
        last = index
    return "\n".join(shown)


def cut(text):
    lines = text.splitlines()
    return "\n".join(lines[:MAX_PRINT] + ([f"... {len(lines) - MAX_PRINT} more lines"] if len(lines) > MAX_PRINT else []))
