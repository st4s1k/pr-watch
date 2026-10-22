# terminal

Open terminal on a card: a background review session's tmux window in the page. It hooks nothing: the top uses its
modules.

- `terminal.py`: the terminal: `tmux attach` on a pseudo-terminal of the dashboard's server.

The top reaches a module by its name through `api.py` (`from terminal.api import terminal`; `bin/core/moved.py`) until
the api narrows to the few names they give.

`dashboard/termsession.py` follows when what it takes of the top comes in through the host.
