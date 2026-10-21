"""The merged feature: PRs merged within merged_keep stay on the page, in violet (others' in the Merged list at the end
of All, yours in the same list at the end of My PRs), with × to remove one, Delete branch, and a list's Clear all and
Delete merged branches… (README.md beside it: what it takes, what it gives, the files it owns). register(host) plugs
it in; the dashboard calls cards() for the page."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from merged import cards as shown, marks, read, routes  # noqa: E402

FOLDER, REMOVE, BRANCH, CLEAR, BRANCHES, LOCAL = (read.FOLDER, routes.REMOVE, routes.BRANCH, routes.CLEAR,
                                                routes.BRANCHES, routes.LOCAL)
merged_prs = read.read                                 # (state_dir) -> {"<repo>#<number>": a merged PR as last read}
cards = shown.cards                                    # (host, config, open repos) -> {"prs", "mine", "keep"}


def after_check(host, config, state_dir, at):
    """The check's turn: the merged PRs read again, the marks of long-gone ones dropped. Never raises."""
    read.refresh(host, config, state_dir, at)
    try:
        marks.prune(state_dir, host.clock(), read.keep(config))
    except OSError:                                       # tried again at the next check
        pass


def register(host):
    """Reads the merged PRs after each check of the watcher (check) and serves × and Delete branch, Clear all
    and Delete merged branches… (routes). merged_keep is one of config.json's own keys (Settings → General), not a
    block of its own."""
    host.on("check", lambda config, state_dir, at: after_check(host, config, state_dir, at))
    host.on("routes", lambda: routes.table(host))
