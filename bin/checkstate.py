"""A check's state in one word, red, running or green, the same for every reader: a PR's checks on its card
(bin/cardread.py) and main's own CI (bin/mainci.py). A check run as GraphQL gives it (status COMPLETED, conclusion
SUCCESS) or as REST does (completed, success), or a commit status (its context and state)."""

PASSED = ("SUCCESS", "NEUTRAL", "SKIPPED")             # a finished check run's conclusions that are no failure
STATUSES = {"SUCCESS": "green", "PENDING": "running", "EXPECTED": "running"}   # a commit status's; FAILURE, ERROR: red


def of(item):
    """red, running or green, for a check run (status, conclusion: any case) or a commit status (state)."""
    if "context" in item:
        return STATUSES.get(item.get("state"), "red")
    if str(item.get("status") or "").upper() != "COMPLETED":
        return "running"
    return "green" if str(item.get("conclusion") or "").upper() in PASSED else "red"
