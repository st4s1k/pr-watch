"""The Merge feature: at each check while Merge is on (auto_merge.on, off by default: the last switch of My PRs'
flow), a PR of yours into its repo's main branch, approved, green, mergeable, not a draft, with nothing open on its
card, is merged by PR Watch (README.md beside it: what it takes, what it gives, the files it owns). register(host)
plugs in its block of config.json; the watcher calls run() for each repo, the dashboard line() for each card."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from automerge import approval, merge, record, rules  # noqa: E402

DEFAULTS, METHODS = merge.DEFAULTS, merge.METHODS
on, method = merge.on, merge.method                    # (config) -> the switch; how it merges
run = merge.run                                        # (host, config, repo, prs, main) -> the actions.log lines
line = merge.line                                      # (config, records, repo name, pr, main) -> the card's line
records = record.of                                    # (state_dir) -> what it did, for line()
waits = rules.waits                                    # (pr, main) -> (kind, words)
# whether a person's approval covers the head: the commits a person approved (gh's latestReviews, PR Watch's own left
# out); the watcher's compare of the earlier ones with the head (only rebased?), kept per head; what it kept, for a card
approvals, compare_approvals, compared, same_as = approval.people, approval.compare, approval.kept, approval.same_as
stands = approval.stands                               # (pr, commit) -> a review there still holds for the head
not_compared = approval.not_compared                   # (state_dir, key, head, commits) -> those not told apart yet
forget_compares = approval.forget                      # (state_dir, repo name, open numbers): closed PRs' compares go
REVIEW = rules.REVIEW                                  # [(holds(pr), words(pr))]: what its private review leaves open
RULE = {"match": "^(" + "|".join(value for value, _ in METHODS) + ")$", "choices": [list(m) for m in METHODS],
        "rule": "Squash, Merge commit or Rebase"}      # Settings → My PRs' list (bin/setup.py RULES)


def register(host):
    """Its block of config.json, auto_merge, with its defaults (settings)."""
    host.on("settings", lambda: {"auto_merge": dict(DEFAULTS)})
