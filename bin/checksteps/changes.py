"""What changed on each PR since the last check, from the cards before and after (the page's "› each PR"). A table of
(what to compare, the words), never an if-chain: a new kind of change is a new row."""
from typing import Any, Callable, Dict, Iterable, List, Tuple

Card = Dict[str, Any]
Said = Tuple[str, bool]                                # the words, and whether it needs a look (amber)


def head(old: Card, new: Card) -> List[Said]:
    return [(f"pushed {new['head'][:7]}", False)] if (old.get("head") or "")[:7] != (new.get("head") or "")[:7] else []


def failing(card: Card) -> List[str]:
    return [one["name"] for one in ((card.get("ci") or {}).get("failing") or [])]


def checks(old: Card, new: Card) -> List[Said]:
    return ([(f"{name} passed", False) for name in failing(old) if name not in failing(new)]
            + [(f"{name} failed", True) for name in failing(new) if name not in failing(old)])


REVIEWS = {"APPROVED": "approved", "CHANGES_REQUESTED": "changes requested"}


def review(old: Card, new: Card) -> List[Said]:
    moved = new.get("reviewDecision")
    return [(REVIEWS[moved], False)] if moved != old.get("reviewDecision") and moved in REVIEWS else []


def conflict(old: Card, new: Card) -> List[Said]:
    return ([("conflict with its base", True)]
            if new.get("mergeable") == "CONFLICTING" and old.get("mergeable") != "CONFLICTING" else [])


ROWS: Tuple[Callable[[Card, Card], List[Said]], ...] = (head, checks, review, conflict)


def cards_of(repo: Card) -> Dict[int, Card]:
    return {one["number"]: one for one in (repo.get("prs") or []) + (repo.get("mine") or [])}


def line(text: str, amber: bool = False) -> Dict[str, Any]:
    return {"text": text, "amber": amber}


def of(before: Dict[str, Card], after: Dict[str, Card], news: Iterable[Tuple[str, int, str]]) -> List[Dict[str, Any]]:
    """[{repo, number, said: [{text, amber}]}] for every PR of every repo, in number order: what moved since `before`
    (the cards of the check before, {repo name: cards}), or "no change". news: (repo name, number, words) of the
    watcher's look, "api #3: reply from james"; a repo never read before says "first look"."""
    told: Dict[Tuple[str, int], List[str]] = {}
    for name, number, text in news:
        told.setdefault((name, number), []).append(text.split(": ", 1)[1] if text.startswith(f"{name} #{number}: ") else text)
    found = []
    for name, repo in after.items():
        old = before.get(name) or {}
        gone = {number: card for number, card in cards_of(old).items() if number not in cards_of(repo)}
        now = cards_of(repo)
        for number in sorted(set(now) | set(gone)):
            if repo.get("stale"):                      # GitHub was not read for this repo: its cards are the old ones
                said = [line(f"not read: {repo.get('error') or 'no answer'}", True)]
            elif not old.get("fetchedAt"):
                said = [line("first look")]
            elif number in gone:
                said = [line("closed or merged")]
            elif number not in cards_of(old):
                said = [line("opened")]
            else:
                said = [line(text, amber) for row in ROWS for text, amber in row(cards_of(old)[number], now[number])]
            said += [] if repo.get("stale") else [line(text) for text in told.get((name, number), [])]
            found.append({"repo": name, "number": number, "said": said or [line("no change")]})
    return found
