"""After a rebase ends (bin/fixmove.py brings each result): the fixes staged for PR Watch's push (staged.py) and the read the
review has of them stay together. The rebase's wait ("waits": "rebase") is over; when PR Watch rebased the PR, the
review's read moved to the new head with it (bin/myprs/selfcarry.py) and the staged work is checked against it: the same
change on the new head keeps the read, any other change takes it back and the review is told to read the work again."""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
import localreview  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from core.files import locked  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs.api import difflines, selfcarry  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
SHORT = 7                                              # characters of a commit's name


def after_rebase(config, repo_name, number, result, now):
    """A rebase of the PR ended (`result`: bin/rebase/'s): its wait is cleared, and the staged fixes the review read
    are read again when they are no longer the change it read on the new head. Never raises."""
    try:
        state_dir = config["state_dir"]
        kept = fixpush.of(state_dir, repo_name, number)
        if kept.get("waits") == "rebase":
            fixpush.change(state_dir, repo_name, number, {"waits": None})
        if result.get("state") == "rebased" and result.get("newHead") and kept.get("staged"):
            changed(config, repo_name, number, result["newHead"], now)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: the staged fixes were not checked after the rebase: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"], repo=repo_name)


def changed(config, repo_name, number, new, now):
    """The review's read of the staged work at `new`, its head: the same change keeps the read (its changed lines
    where `new` puts them), another change drops it and the review is told to read the work again. A work git cannot
    read keeps the read: the push looks again and holds it with a call on the card."""
    from apppush import staged                         # here: it imports pushfixes, which imports apppush
    record = selfreview.read(config, repo_name, number) or {}
    local = record.get("local") or {}
    folder = local.get("folder")
    if record.get("head") != new or not localreview.current(record) or not folder or folder == localreview.SENT:
        return
    code, diff = localreview.git(folder, *localreview.DIFF, new, "--")
    if code:
        return
    same = localreview.patch_id(folder, diff) == local["patch"]
    path = selfreview.record_path(config, repo_name, number)
    with locked(path):
        record = selfreview.read(config, repo_name, number) or {}
        if record.get("head") != new or record.get("local") != local:
            return                                     # a read or a new head came meanwhile: that one stands
        if same:
            record["local"]["lines"] = difflines.changed(diff)
        else:
            selfcarry.drop_read(record)
        prwatch.write_json(path, record)
    if same:
        return
    thread.say(config["state_dir"], repo_name, number, thread.YOU, thread.REVIEW, [],
               staged.SAID.format(where="in " + folder), now, who=devtell.who(config, repo_name, number), folder=folder)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: the staged fixes changed with the rebase to "
                                            f"{new[:SHORT]}: the review reads them again")
