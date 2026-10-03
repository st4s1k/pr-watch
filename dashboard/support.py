"""Buy me a coffee: the maintainer's donation details, read only from support.json (tracked)."""
import json


def read(path):
    """{label, method, phone, note} from the file at `path`, or None when it is missing, unreadable or says nothing:
    then the page hides the button."""
    try:
        with open(path, encoding="utf-8") as source:
            raw = json.load(source)
    except (OSError, ValueError):
        return None
    if not isinstance(raw, dict):
        return None
    info = {key: str(raw.get(key) or "").strip()[:200] for key in ("label", "method", "phone", "note")}
    if not (info["method"] or info["phone"]):
        return None
    info["label"] = info["label"] or "Buy me a coffee"
    return info
