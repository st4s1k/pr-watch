"""What every --settings of a session PR Watch starts holds besides its own hook: Claude Code's attribution off, so a
commit gets no "Co-Authored-By: Claude" trailer and a PR no "🤖 Generated with Claude Code" line, whatever a skill
remembers. Why: on 2026-10-15 a session opened a service repo's PR #107 with that line as its last one; the maintainer: "this
is unacceptable". The key is Claude Code's `attribution` (`includeCoAuthoredBy` is its deprecated form)."""
from __future__ import annotations

import json
from typing import Any, Dict

ATTRIBUTION_OFF: Dict[str, Any] = {"commit": "", "pr": "", "sessionUrl": False}


def dumps(hooks: Dict[str, Any]) -> str:
    """The --settings JSON of a launch: its `hooks` (Claude Code's hooks setting), the attribution off and no
    suggested prompt."""
    return json.dumps({"hooks": hooks, "attribution": ATTRIBUTION_OFF, "promptSuggestionEnabled": False})
