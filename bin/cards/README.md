# cards

What a PR's card says that is no other plugin's: who opened it, your PR's commits, the ticket it names. It hooks
nothing: the top uses its modules.

- `authors.py`: who opened each PR and their names, kept for the cards and Recent.
- `minecommits.py`: a PR of yours keeps one commit: the card's count of them.
- `ticketkey.py`: the Jira key a PR names in its branch, title or description.
- `minechecks.py`: your PR's checks on its card: the ones GitHub requires and their state.
- `recency.py`: a card's last activity: the newest of its events.

The top reaches a module by its name through `api.py` (`from cards.api import authors`; `bin/core/moved.py`) until the
api narrows to the few names they give.

The card's read (`bin/cardread.py`) and the rest of the map's cards rows follow.
