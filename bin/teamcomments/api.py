"""The teammates' comments feature: a teammate's open review thread on a PR of yours, a comment of theirs in its
conversation and a review's own text, shows on its My PRs card as a finding, "from <login>", and a change request
turns the card amber (README.md beside it: what it takes, what it gives, the files it owns). register(host) plugs it
in; the dashboard calls card() for each card, the carry take() for what your session is told with the PR's Auto-fix
on (bin/teamcarry.py), Auto-fix's own session pending() and retell() (bin/takeover.py), your session's command say()
(bin/commentreport.py), Auto-push and the calls flow() and calls() (bin/pushready.py, bin/needsyou.py), the push seen
pushed(), replies() and unanswered() (bin/pushseen.py), and your session's post-replies reply() and every_reply()
(bin/postreplies.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import authors, cards, fresh, marks, post, read, readback, routes, said, settled, told  # noqa: E402

FOLDER, MARK, MARKS, POST = read.FOLDER, routes.MARK, marks.MARKS, routes.POST
STATES, FIXED, CALL, UNCHANGED = said.STATES, said.FIXED, said.CALL, said.UNCHANGED   # your session's word
label, place, named = read.label, read.place, read.named   # a thread's short name, its place, the thread a name names
where_is = read.where_is                               # its place after a name: "at src/db.py:42", "in a review"
labels = read.labels                                   # (a PR's record as read) -> its labels, as commands list them
unresolved = read.unresolved                           # GitHub has the thread open
newest = read.newest                                   # its newest teammate's comment: what a word has seen
card = cards.card                                      # (state_dir, repo name, number) -> the card's part, or None
take = told.take                                       # (state_dir, repo name, number, ready) -> the ones to tell
waiting = told.waiting                                 # (state_dir, repo name, number) -> {label: when}: told, no word
pending, retell = told.pending, told.retell           # the labels a session would be told now; told again
found, marked, words = read.read, marks.of, said.of    # (state_dir) -> the read, your marks, your session's words
say = said.say                                         # your session's word on one thread (bin/commentreport.py)
flow, calls = settled.flow, settled.calls             # what waits: for Auto-push, and the calls
fixes, pushed = settled.fixes, settled.pushed          # the push's words; the push carried these fixes
replies, reply = settled.replies, post.post            # the drafts to post after that push; Post's path, for one
unanswered = fresh.unanswered                          # of those, the ones GitHub still has with no reply of yours
unasked, asked = settled.unasked, said.asked           # the fixes the review was not asked to read; asked now
bot, same_login = authors.bot, authors.same            # (a node with its author) -> a bot's; (login, me) -> yours
every_reply = readback.on                              # (config) -> Post every reply: "not changed" replies go up too


def after_check(host, config, state_dir, at):
    """The check's turn: your PRs that moved read again, the marks, words and told comments of what is gone dropped, a
    post that timed out settled by the read. Never raises."""
    read.refresh(host, config, state_dir, at, said.unsure(state_dir))   # a post that may have landed: read now
    try:
        now = read.read(state_dir)
        marks.prune(state_dir, now)
        said.prune(state_dir, now)
        said.landed(state_dir, now)                       # a post that timed out: there, or Post comes back
        told.prune(state_dir, now)
    except OSError:                                       # tried again at the next check
        pass


def register(host):
    """Reads your PRs' teammates' comments after each check of the watcher (check), keeps the card's marks and posts
    a drafted reply on your Post (routes)."""
    host.on("check", lambda config, state_dir, at: after_check(host, config, state_dir, at))
    host.on("routes", lambda: routes.table(host))
