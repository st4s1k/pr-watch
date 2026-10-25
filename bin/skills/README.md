# skills

The skills PR Watch installs: where each lives, the old copies, a skill's steps, the channels' end and the ticket
board. It hooks nothing: the top uses its modules.

- `skillfiles.py`: where an installed skill lives and what it holds.
- `skillold.py`: the skills an older install linked into a copy of pr-watch.
- `skillsteps.py`: a skill's "How it works": its SKILL.md cut into steps.
- `skilltree.py`: one skill's files three-way (yours, the release's, the base) and a skill's folder written whole.
- `skillauthor.py`: which Claude session made an edit to an installed skill.
- `channelsgone.py`: channels are gone: each sync closes the ones an older version opened.
- `ticketboard.py`: the ticket board as an Extra of the setup.

The top reaches a module by its name through `api.py` (`from skills.api import skillfiles`; `bin/core/moved.py`) until
the api narrows to the few names they give.

`bin/skillsync.py`, `bin/skillclash.py`, `bin/skilltaken.py`, `bin/skilltalk.py` and `bin/extras.py` follow when what
they take of the top (the config, a failure's report) comes in through the host.
