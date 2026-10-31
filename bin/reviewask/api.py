"""The asking of reviewers (README.md beside it: what it takes, what it gives, the files it owns). At the check after
PR Watch's session's PR on a ticket is first seen, My tickets' flow asks one recent reviewer when GitHub requested
nobody (first(), bin/tickets/reviewers.py). After a push, the
watcher's My PRs step asks again whoever lost an approval or a change request to it (again(), bin/minesteps.py),
from the facts the card keeps (reviewed(), bin/cardread.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviewask import again as asking_again, commenters as asking_commenters, recent  # noqa: E402

first = recent.ask                                     # (host, config, repo, number) -> [the login asked] or []
again = asking_again.run                               # (host, config, repo, prs) -> the actions.log lines
again_on = asking_again.on                             # (config) -> Ask again after fixes is on
reviewed = asking_again.reviewed                       # (gh's latestReviews, me) -> the reviews a push can lose
commenters = asking_commenters.of                       # (team, head, me) -> the logins who only commented, fixes pushed
to_compare = asking_again.to_compare                   # (pr) -> the earlier heads its reviews were given at
SEARCH, PR = recent.SEARCH, recent.PR                  # Ask for reviewers' two GraphQL reads: the merged PRs, the PR's requests
