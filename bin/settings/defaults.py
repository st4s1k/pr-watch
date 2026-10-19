"""config.json's keys and their defaults: a key left out, null or empty takes its default (loading.py expand(), and
Settings shows it). A feature's own block (auto_merge, …) is not here: it gives its defaults through the host's
settings point."""
from __future__ import annotations

import sys
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.installed import APP  # noqa: E402
from settings.rules import DEFAULT_LEVEL  # noqa: E402

DEFAULTS: Dict[str, Any] = {
    "title": "PR watch",
    "github_host": "github.com",
    "me": "",
    "state_dir": "~/Library/Application Support/PR Watch/state" if APP else "~/.pr-watch",
    "check_interval": 60,
    "working_hours": {"on": False, "from": "08:00", "to": "19:00"},   # off: always working
    "after_hours_interval": 3600,
    "notifications": True,
    "label": "local.pr-watch",
    "jira_site": "", "jira_team": "",
    "tickets_dir": "~/tickets",
    "reference_repos": [],
    "approval_skip_checks": [],
    "update_check_interval": 21600, "update_branch": "",
    "auto_update": False, "update_beta": False,         # update_beta: pre-releases too (Beta updates, bin/updates/)
    "update_show_whats_new": True,                      # What's new opens by itself after an update
    "session_list": False,
    "merged_keep": 86400,                               # s a merged PR stays on the page; 0: none (bin/merged/)
    "phone_access": False,                              # Open on your phone, on the same Wi-Fi (bin/phone/)
    "auto_review": {},
    "errors": {},
    "repos": [],
    "review_level": DEFAULT_LEVEL,                      # what a review may do: EVERYONE_LEVELS; rules: LEVELS
    "auto_approve": False,                              # a pass that finds nothing outstanding approves by itself
    "suggest_conflicts": True,                          # a PR in conflict with main gets a short pass (bin/rebase/)
    "investigate_checks": True,                         # a failing check gets a short pass (bin/checkpass.py)
    "groups": {},                                       # {name: [login, ...]}: named sets of authors, used in rules
    "rules": [],                                        # [{repo?, author? or group?, review_level?, auto_approve?}]
    "auto_rebase": {"on": False}, "auto_fix": {"on": True, "new_prs": True},   # My PRs' title switches; new_prs:
    "auto_push": {"on": True},                          # New PRs start with Fix on (bin/myprs/autofix.py)
    "solve_conflicts": {"on": True},                    # Solve conflicts by itself, My PRs (bin/solveconflict.py)
    "ask_again": {"on": True},                          # Ask again after fixes, Settings › Automation (bin/reviewask/)
    "post_every_reply": {"on": True},                   # Post every reply, Settings › Automation (teamcomments/readback.py)
}
AUTO_DEFAULTS: Dict[str, Any] = {                      # model, effort: "": Claude Code's; mine: My PRs' Auto review
    "enabled": True, "max_lines": None, "max_per_day": None, "background": True, "session_minutes": 30,
    "stay_open_minutes": 30, "quiet_minutes": 5, "max_wait": 900, "model": "", "effort": "",
    "at_once": {"prs": 1, "mine": 1}, "mine": {"on": True}, "when_busy": "ask"}   # (minereview.py); busyfront.py
AT_ONCE_MOST = 8                                       # auto_review.at_once: passes at once per queue, 1 to this
AT_ONCE_QUEUES = {"prs": "PR reviews", "mine": "My PRs"}   # prs: other people's PRs; mine: your private reviews
