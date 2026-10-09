"""The one place the fetch reaches the network, and the checks every answer gets: the page is still where it was, and
it still shows its licence. Tests pass their own `get` instead of web_get."""
import urllib.error
import urllib.request

AGENT = "writing-std-references/1 (+fetch.py)"


class Stop(Exception):
    """A source that moved, went or changed its licence: why, in one sentence."""


def web_get(url):
    """(the address that answered, its text)."""
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": AGENT}), timeout=60) as reply:
            return reply.geturl(), reply.read().decode("utf-8")
    except urllib.error.HTTPError as error:
        raise Stop(f"{url} answers {error.code}, so the page is gone or moved.")
    except (urllib.error.URLError, OSError) as error:
        raise Stop(f"{url} cannot be reached ({error}).")


def page(get, url):
    """The text at `url`; a Stop when it answers from another address."""
    answered, text = get(url)
    if url.rstrip("/") != answered.rstrip("/"):
        raise Stop(f"{url} moved to {answered}.")
    return text


def licensed(text, source, where):
    """A Stop when `text` no longer shows the source's licence mark."""
    if source["marker"] not in text:
        raise Stop(f"{where} no longer says \"{source['marker']}\", so the licence may have changed.")
