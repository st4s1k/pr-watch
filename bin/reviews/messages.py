"""A message to one of your Claude sessions, as PR Watch sends it: core's messenger (core/messenger.py) with Claude
Code's session list (bin/health/) and the model of a session that answers (models.ANSWERS). The door (tell.py) uses
send() here, and is its only caller: for your PR's session (bin/threadcarry.py), a ticket's (Build it), a chat's, a
review's report and answer (bin/reporttell.py, bin/threadsender.py), the session whose skill edit clashes with an
update (bin/skilltalk.py), a paused pass's "go on" (bin/pausepass.py), the nudge to keep going (keepgoing.py), a dev
session given back (bin/devend.py) and your session's message to the review (bin/threadreview.py).
A session PR Watch started is told in the mode it runs in (core/ownmodes.py), so Claude Code does not hold the
message for a click in its window; one of yours in the messenger's own (don't-ask), so it may still be held."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import messenger, ownmodes  # noqa: E402
from health import api as health  # noqa: E402
from reviews import models, storyfooter  # noqa: E402


def send(config: Dict[str, Any], target: Dict[str, Any], text: str,
         found: Optional[List[Dict[str, Any]]] = None) -> Tuple[str, str]:
    """The message to the session (target: {name, session, cwd}), from the state folder, in the session's own mode
    when PR Watch started it: (status, notice). found: Claude Code's session list, read when not given."""
    state = config["state_dir"]
    text = storyfooter.added(state, target.get("session"), text)   # a story's session: its PRs now, added by code
    return messenger.send(target, text, state, health, models.flags(models.of(config, models.ANSWERS)), found,
                          ownmodes.of(state, target.get("session")) or messenger.MODE)
