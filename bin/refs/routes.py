"""Settings' reference repos on the dashboard (the host's routes point):
    GET  /api/refs         {repos}: the reference repos (config reference_repos), as the last fetch left them: per
                           repo the default branch, the commit read, when it was fetched, the last failure
                           (refs.json, no git, no network)
    POST /api/refs/fetch   Fetch now: git fetch each one (never their files or branches), then {ok, message (for the
                           toast), repos}; 500 when one failed"""
from __future__ import annotations

import sys
import traceback
from typing import TYPE_CHECKING, Any, Callable, Dict, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from refs.refs import SOURCE, status, sync  # noqa: E402

if TYPE_CHECKING:
    from core.host import Host

Settings = Callable[[], Dict[str, Any]]
Handler = Callable[[Any, str], Tuple[int, Dict[str, Any]]]


def fetch_now(host: Host, config: Dict[str, Any]) -> Dict[str, Any]:
    """Fetch now: every reference repo fetched (refs.sync). {ok, message (for the toast), repos}."""
    records = sync(host, config)
    failed = [record for record in records if record["error"]]
    if failed:
        message = "; ".join(f"{record['name']}: {record['error']}" for record in failed)[:300]
    else:
        message = f"fetched {len(records)} reference repo{'' if len(records) == 1 else 's'}"
    return {"ok": not failed, "message": message, "repos": records}


def table(host: Host, settings: Settings) -> Dict[Tuple[str, str], Handler]:
    """{(method, path): handler(request, state_dir) -> (status, answer)}; settings() is config.json as it is now."""
    def listed(query: Any, state_dir: str) -> Tuple[int, Dict[str, Any]]:
        return 200, {"repos": status(settings())}

    def fetched(request: Any, state_dir: str) -> Tuple[int, Dict[str, Any]]:
        try:
            result = fetch_now(host, settings())
        except Exception as failure:
            result = {"ok": False, "message": f"fetch failed: {str(failure)[:200]}"}
            host.report(SOURCE, "error", f"Fetch now failed: {failure}", traceback.format_exc(), state_dir=state_dir)
        return 200 if result["ok"] else 500, result
    return {("GET", "/api/refs"): listed, ("POST", "/api/refs/fetch"): fetched}
