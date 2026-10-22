"""A plugin's modules moved in whole from the top of bin/ and dashboard/, reached by name through its api until the
api narrows to the few names they give (ARCHITECTURE.md, "Where each file goes"). In api.py:

    MODULES = ("ticketkey", "authors")
    __getattr__ = moved.reach(__name__, MODULES)

and the top imports `from cards.api import ticketkey`: the module is loaded at its first use, so the api loads none
of them by itself and no import goes round in a circle."""
from __future__ import annotations

import importlib
from types import ModuleType
from typing import Callable, Sequence


def reach(api: str, names: Sequence[str]) -> Callable[[str], ModuleType]:
    """The __getattr__ of the api module `api` ("cards.api"): one of `names`, a module of its plugin, loaded."""
    package = api.rsplit(".", 1)[0]

    def module(name: str) -> ModuleType:
        if name in names:
            return importlib.import_module(f"{package}.{name}")
        raise AttributeError(f"module {api!r} has no attribute {name!r}")
    return module
