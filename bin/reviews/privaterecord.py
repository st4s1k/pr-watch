"""A private review's record, <state_dir>/self-review/<repo>/<pr>.json: where it is and how it is read. The review
itself is the top's (bin/selfreview.py); a run's findings come from here (runs.py)."""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

FOLDER = "self-review"


def folder(config: Dict[str, Any], repo_name: str) -> str:
    return os.path.join(config["state_dir"], FOLDER, repo_name)


def path(config: Dict[str, Any], repo_name: str, number: Any) -> str:
    return os.path.join(folder(config, repo_name), f"{int(number)}.json")


def read(config: Dict[str, Any], repo_name: str, number: Any) -> Optional[Dict[str, Any]]:
    """A PR's record, or None (never reviewed here, or a file that does not read)."""
    try:
        with open(path(config, repo_name, number)) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None
