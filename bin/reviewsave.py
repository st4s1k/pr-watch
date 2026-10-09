"""Automatic review's settings (auto_review) as Settings' Save keeps them (bin/setup.py validate()): its switches as
true or false, its numbers whole and checked by their rules as the page checks them, the workers per queue (empty:
1), My PRs' Auto review (bin/minereview.py: on unless turned off), the model and effort per kind
(bin/reviews/models.py), the answer kept for a PR sent to the front of a full queue (when_busy: bin/busyfront.py), and
the limits (empty or 0: none). A field left out, null or empty takes its default."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import minereview  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402


def cleaned(raw, given, number, check):
    """raw's auto_review cleaned. given, number and check: validate()'s own (a value or its default; a whole number
    checked by its rule; a rule checked), which keep each broken field's error."""
    review = raw.get("auto_review") if isinstance(raw.get("auto_review"), dict) else {}
    found = {key: bool(given(key, review, prwatch.AUTO_DEFAULTS)) for key in ("enabled", "background")}
    for key in ("session_minutes", "stay_open_minutes", "quiet_minutes", "max_wait"):
        found[key] = number(f"auto_review.{key}", review, prwatch.AUTO_DEFAULTS)
    at_once = review.get("at_once") if isinstance(review.get("at_once"), dict) else {}
    found["at_once"] = {key: number(f"auto_review.at_once.{key}", at_once, prwatch.AUTO_DEFAULTS["at_once"])
                        for key in prwatch.AT_ONCE_QUEUES}
    found["mine"] = {"on": minereview.on({"auto_review": review})}
    found.update(reviews.clean_models(review, check))   # model and effort: the old keys, and per kind
    found["when_busy"] = str(given("when_busy", review, prwatch.AUTO_DEFAULTS)).strip()
    check("auto_review.when_busy", found["when_busy"])
    for key in ("max_lines", "max_per_day"):
        found[key] = number(f"auto_review.{key}", review, prwatch.AUTO_DEFAULTS) or None
    return found
