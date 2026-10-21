"""pr-watch-ctl.sh's chat: a chat's session shows a message in the thread. The command is the chat feature's
(bin/chat/ctl.py), run on the app's host.
    chatctl.py <id> <kind> "<text>" [--file <path>] [--old <before> --new <after> --undo <token>] [--source <label>=<link>]..."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chat import api as chat  # noqa: E402
import chatuses  # noqa: E402,F401  (each use's spec, added)
import prwatch  # noqa: E402

if __name__ == "__main__":
    sys.exit(chat.run_ctl(prwatch.HOST, sys.argv[1:]))
