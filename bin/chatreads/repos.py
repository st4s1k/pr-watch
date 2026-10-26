"""What a word names and says: a watched repo by its short name or owner/name, and a title or name on one line."""
import sys
from typing import Any, Dict, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.log import one_line  # noqa: E402


def repo_of(config: Mapping[str, Any], key: str) -> Dict[str, Any]:
    """The configured repo called `key`. Raises ValueError, naming the known ones."""
    for repo in config.get("repos") or []:
        if key in (repo["name"], repo["repo"]):
            return repo
    known = ", ".join(repo["name"] for repo in config.get("repos") or []) or "none"
    raise ValueError(f"no repo {key}; known: {known}")



def said(value: Any) -> str:
    """A title or a name on one line; "" for none."""
    return one_line(value or "")
