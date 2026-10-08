"""What the review timer's turn said, told (background.tick, settle and their kin give (line, note) pairs): each line in
actions.log, each note a notification whose click opens that PR's card in the dashboard (core/pagelink.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402
from core import pagelink  # noqa: E402


def tell(config, said):
    """What tick() or settle() said: each line in actions.log, each note a notification (a click opens the PR's card).
    What failed is in errors.log already (prwatch.report, where it was found), and an error there was announced by
    report() itself: its line has no note, so it is not said twice."""
    quiet = not prwatch.notifications_on(config) or prwatch.after_hours(config)   # none outside the working hours
    for line, note in said:
        prwatch.log_action(config["state_dir"], line)
        found = prwatch.PR_LINE.match(line)
        if note and found and not quiet:
            name, number = found.group("name"), int(found.group("number"))
            repo = next((entry for entry in config["repos"] if entry["name"] == name), None)
            prwatch.notify(config, note, url=repo and prwatch.pr_url(repo, number), group=f"{name}#{number}",
                           subtitle="Background review", card=repo and pagelink.card(name, number))
