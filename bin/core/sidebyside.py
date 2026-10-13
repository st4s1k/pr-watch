"""Calls side by side, their answers in order: a look reads its PRs' reviews, comments and threads at once
(bin/watch-prs.py check), as the cards' read does with its own pool (bin/cardread.py)."""
from __future__ import annotations

from concurrent.futures import FIRST_EXCEPTION, ThreadPoolExecutor, wait
from typing import Callable, Iterable, List, TypeVar

Item = TypeVar("Item")
Answer = TypeVar("Answer")


def answers(work: Callable[[Item], Answer], items: Iterable[Item], at_once: int) -> List[Answer]:
    """[work(item) for item in items], up to `at_once` of them side by side. At the first failure the calls not
    started yet never start (a GitHub that refuses or is out of reach gets no more of them) and the running ones end;
    then the first failure in the items' order is raised, as one after another would."""
    pool = ThreadPoolExecutor(max_workers=at_once)
    asked = [pool.submit(work, item) for item in items]
    try:
        wait(asked, return_when=FIRST_EXCEPTION)
    finally:
        pool.shutdown(cancel_futures=True)
    return [answer.result() for answer in asked]       # each one before a failure started first: none was cancelled
