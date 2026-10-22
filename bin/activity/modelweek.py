"""Activity's numbers of the week: one line per kind of session and the model it ran with (bin/reviews/models.py), so
the trial of a cheaper model can be judged. From sessions.log (bin/reviews/history.py) and each session's own log
(bin/core/sessionfile.py), the sessions started in the last DAYS days, each once (a reopened one has its pass's id):
passes, new findings a pass (private passes only: bin/passfound.py), the findings later passes raised on code it had
read (missed), its use in units a pass and its share of all these sessions' units (units weigh tokens as the plan does, Sonnet 0.6 of Opus, so the shares compare;
Settings › Usage, bin/planusage/, shows PR Watch's share in % of your plan). A session resumed
later (Open terminal, your session's message to the review) writes the same session file: its use counts on its pass's line.
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
from health import api as health  # noqa: E402
from core import clock  # noqa: E402
from reviews import api as reviews  # noqa: E402
from core import sessionfile  # noqa: E402

DAYS = 7
ORDER = [kind for kind, _ in reviews.SESSION_KINDS]


def grouped(config, since):
    """{(kind, model, effort): the sessions' rows} of the sessions started since `since`, each once."""
    groups = {}
    for row in reviews.each_pass_once(row for row in reviews.session_book(config)
                                      if row.get("kind") in ORDER and row["startedAt"] >= since):
        groups.setdefault((row["kind"], row.get("model"), row.get("effort")), []).append(row)
    return groups


def mean(values):
    return round(sum(values) / len(values), 1) if values else None


def lines(config, now=None):
    """[{kind, label, model (in words), passes, found (new findings a pass; None when no pass recorded them), missed
    (later findings on code they had read; None when none could be told), units (a pass; None without logs), share (%
    of all the lines' units)}], in Settings' order of kinds, then by model."""
    since = ((now or clock.clock()) - timedelta(days=DAYS)).strftime(clock.STAMP)
    found = []
    for (kind, model, effort), rows in grouped(config, since).items():
        used = [done["units"] for row in rows if row.get("session")
                and (done := sessionfile.tally(health.transcript(row["session"])))]
        later = [row["missedLater"] for row in rows if "missedLater" in row]
        found.append({"kind": kind, "label": reviews.KIND_LABELS[kind],
                      "model": reviews.model_word({"model": model, "effort": effort}) or "not kept",
                      "passes": len(rows),
                      "found": mean([row["found"] for row in rows if isinstance(row.get("found"), int)]),
                      "missed": sum(later) if later else None, "units": round(sum(used) / len(used)) if used else None,
                      "spent": sum(used)})
    total = sum(line["spent"] for line in found)
    for line in found:
        line["share"] = round(line.pop("spent") * 100 / total) if total else None
    return sorted(found, key=lambda line: (ORDER.index(line["kind"]), line["model"]))
