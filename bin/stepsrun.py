"""The watcher's turn at the check's steps (bin/checksteps/): where each of its four steps ends, said in one place so
bin/pr-watchd.py stays short. Nothing here writes in a dry run: the watcher does not call it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background, cardread, reporead  # noqa: E402,E401
from netpause import api as netpause  # noqa: E402
import prwatch  # noqa: E402
from checksteps import api as checksteps  # noqa: E402

NEWS = []                                              # (repo name, PR number, words) of each new line of the look, e.g.
                                                       # ("api", 3, "api #3: reply from james")


def safely(state, what, change):
    """The panel's words never stop the check: a failure in them is one line in actions.log, and the check goes on."""
    try:
        change()
    except Exception as failure:
        prwatch.log_action(state, f"check steps: {what} failed: {prwatch.one_line(failure, 200)}")


def begin(state, at):
    """A check starts: the steps of the one before are kept, GitHub runs."""
    safely(state, "begin", lambda: checksteps.begin(state, at))


def stamp():
    return prwatch.clock().strftime(prwatch.STAMP)


def save_cards(config, state, cards, errors, calls, spans):
    """GitHub is read, every repo (cards: this check's; errors: {repo name: what failed}; calls and spans: each repo's
    gh calls and (start, end), reporead.run's): that step ends with a line per repo and each repo's time. The cards
    are written whole. That step ends, and each PR says what changed since the last check's cards."""
    def read_done():
        summary, lines, repos = checksteps.read_words(cards, errors, calls, spans)
        checksteps.advance(state, "cards", stamp(), summary, lines, extra={"repos": repos, "atOnce": reporead.REPOS_AT_ONCE})

    def cards_done():
        after = cardread.load(config)["repos"]
        total = sum(len(one.get("prs") or []) + len(one.get("mine") or []) for one in after.values())
        checksteps.advance(state, "act", stamp(), f"{total} cards", prs=checksteps.changed(before, after, NEWS))
    safely(state, "the read step", read_done)
    before = cardread.load(config)["repos"]
    cardread.save(config, cards, errors)
    safely(state, "the cards step", cards_done)


def acts_done(config, state, dry_run):
    """The acts are over: one line per switch; with no network they did not run. A dry run writes nothing."""
    if dry_run:
        return
    if netpause.on(state):
        safely(state, "the act step", lambda: checksteps.advance(state, None, stamp(), "no network", state="skipped"))
    else:
        safely(state, "the act step", lambda: checksteps.acted(prwatch.HOST, config, state, stamp(), background.listing(config)))
