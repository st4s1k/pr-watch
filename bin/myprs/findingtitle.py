"""A private review's finding's title (bin/selfreview.py): its point in at most 8 words, the point first ("AC 3 not
met: empty cap still refused"), the words its row of the My PRs card's Open part shows (dashboard/ui/mineitems/).
A pass writes one per finding into its findings file; a finding named again with none keeps the earlier one's. A
finding with none (an older record's, or one the review adds on your local work) shows its problem's first sentence.
The 8 words are asked for, not refused: the accepted picture's own titles have up to 10, and the row wraps a long one
to a second line, never cut with "…".

Why: the maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
structure" (specs/mycard-owners.md, part 4): a row cut its problem's first line with "…" mid-word."""
from __future__ import annotations

import sys
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

MOST_WORDS = 8
LIMIT = 200                                            # characters: a title, not the problem again
FILE_PART = f""" Each finding also has "title": its point in at most {MOST_WORDS} words, the point first, as its row \
on the card says it ("AC 3 not met: empty cap still refused", "The retry never stops on a 400")."""   # FINDINGS_FILE's


def fields(item: Dict[str, Any], before: Optional[Dict[str, Any]] = None) -> Dict[str, str]:
    """A finding's "title" for the record: its own, its spaces made one (up to LIMIT characters); none given: the
    earlier finding's, else none."""
    title = " ".join(str(item.get("title") or "").split())[:LIMIT].strip() or str((before or {}).get("title") or "")
    return {"title": title} if title else {}
