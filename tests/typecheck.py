"""The typed contracts (ARCHITECTURE.md, "Typed contracts"): each feature that moved types its api, and its own tests
check it here. pyright, a fast Python type checker, reads the feature's modules (tests/pyrightconfig.json: the Mac's
Python 3.9). On this Mac only: pyright is never shipped, so a Mac without it skips that check (PYRIGHT names another
one). untyped() needs nothing: the api's functions whose arguments or answer have no type."""
import glob
import inspect
import os
import shutil
import subprocess

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
CONFIG = os.path.join(TESTS, "pyrightconfig.json")


def pyright():
    """The pyright command on this Mac, or None."""
    return os.environ.get("PYRIGHT") or shutil.which("pyright")


def check(feature, names=None):
    """(exit code, what pyright said) for the code of bin/<feature>/: its modules, not its tests; only the modules
    `names` when given (core's typed ones)."""
    paths = sorted(os.path.join(REPO, "bin", feature, f"{name}.py") for name in names) if names else \
        sorted(glob.glob(os.path.join(REPO, "bin", feature, "*.py")))
    done = subprocess.run([pyright(), "--project", CONFIG, *paths], cwd=REPO, capture_output=True, text=True,
                          timeout=120)
    return done.returncode, done.stdout + done.stderr


def untyped(api):
    """The names of `api`'s public functions with an argument or an answer that has no type, sorted."""
    found = []
    for name, value in vars(api).items():
        if name.startswith("_") or not inspect.isfunction(value):
            continue
        signature = inspect.signature(value)
        if signature.return_annotation is inspect.Signature.empty or any(
                one.annotation is inspect.Parameter.empty for one in signature.parameters.values()):
            found.append(name)
    return sorted(found)
