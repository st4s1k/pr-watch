"""The git reads of your local work the review compares with its head (bin/localreview.py): one read of a folder, a
diff's patch id, the commit a ref names, whether a folder holds a commit."""
import hashlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import git as coregit  # noqa: E402
from core.commands import outside  # noqa: E402
from core.log import one_line  # noqa: E402

READS = {"GIT_OPTIONAL_LOCKS": "0", "GIT_TERMINAL_PROMPT": "0"}
DIFF = ("diff", "--no-ext-diff", "--no-textconv", "--no-color", "--no-relative", "--src-prefix=a/", "--dst-prefix=b/")
#        the same for the work read and for the push, whatever your git config says of prefixes, colours or tools


def git(folder, *args, stdin=None):
    """(return code, output) of one git read in `folder`: its output whole, or its error on one line."""
    done = outside(["git", "-C", folder, *args], timeout=60, input=stdin,
                   env=dict(os.environ, **coregit.AUTH, **READS))   # pr-watch's clone fetches what it reads
    return done.returncode, done.stdout if done.returncode == 0 else one_line(done.stderr or done.stdout, 200)


def patch_id(folder, diff):
    """The diff's patch id, whitespace and all (the same change, the same id, wherever its lines sit), "" for no
    change. A diff git takes as no patch (a description fix has no `diff --git` header) is still a change: the hash of
    its text, marked "text-"."""
    if not diff.strip():
        return ""
    code, out = git(folder, "patch-id", "--verbatim", stdin=diff)
    return out.split()[0] if code == 0 and out.split() else "text-" + hashlib.sha1(diff.encode()).hexdigest()


def tip(folder, ref):
    """The commit `ref` names in `folder`, "" when there is none."""
    code, out = git(folder, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    return "" if code else out.strip()


def has(folder, commit):
    """True when `folder` holds `commit`."""
    return not git(folder, "cat-file", "-e", f"{commit}^{{commit}}")[0]
