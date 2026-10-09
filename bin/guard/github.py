"""What PR Watch's own session may not do on GitHub other than a push: merge a PR (gh pr merge, gh api's merge
addresses and mutations, a GitHub tool that merges), or change a branch through the API (gh api writing a ref or a
file, a GitHub tool that pushes files): a branch changes only by its own git push (pushes.py)."""
from __future__ import annotations

import os
import re
import sys
from typing import List

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import paths  # noqa: E402
from guard.words import operands, values  # noqa: E402

GUARD = paths.GUARD
MERGES = f"{GUARD}: this session never merges a PR. Leave the merge to your user."
BRANCHES = f"{GUARD}: this session changes a branch only with its own git push."
MERGE_API = re.compile(r"/pulls/\d+/merge\b|/merges\b|mergePullRequest|enablePullRequestAutoMerge|mergeBranch")
BRANCH_API = re.compile(r"/git/refs\b|/contents/|/git/commits\b|updateRef|createCommitOnBranch|createRef|deleteRef")
GH_VALUED = ("-R", "--repo", "--hostname", "-X", "--method", "-f", "-F", "--field", "--raw-field", "-H", "--header",
             "--input", "-q", "--jq", "-t", "--template", "--cache", "-p", "--preview")
SENDS = ("-f", "-F", "--field", "--raw-field", "--input")   # gh api with one of these is a POST
MERGE_TOOLS = ("merge_pull_request", "mergepullrequest")
BRANCH_TOOLS = ("push_files", "create_or_update_file", "delete_file", "create_branch", "update_ref")


def refusal(words: List[str]) -> str:
    """Why a gh command merges a PR or changes a branch, "" when it does neither."""
    if not words or os.path.basename(words[0]) != "gh":
        return ""
    plain = operands(words[1:], GH_VALUED)
    if plain[:2] == ["pr", "merge"]:
        return MERGES
    if plain[:1] != ["api"]:
        return ""
    if any(MERGE_API.search(word) for word in words):
        return MERGES
    sends = any(arg.split("=", 1)[0] in SENDS for arg in words)
    method = (values(words, "X", ("--method",)) or ["POST" if sends else "GET"])[-1].upper()
    return BRANCHES if method != "GET" and any(BRANCH_API.search(word) for word in words) else ""


def tool_refusal(tool: str) -> str:
    """Why a tool call (an MCP server's) merges a PR or changes a branch."""
    name = tool.lower()
    if any(word in name for word in MERGE_TOOLS):
        return MERGES
    return BRANCHES if "github" in name and any(word in name for word in BRANCH_TOOLS) else ""
