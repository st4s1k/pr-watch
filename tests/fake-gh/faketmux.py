"""A stub tmux for the tests: keeps its sessions under $HOME/.fake-gh/tmux and never talks to a tmux server. Its
command, tests/fake-gh/tmux, starts this module with -S: read from the run's compiled modules (tests/bytecode.py),
importing subprocess, signal and select only in the calls that use them.

    new-session -d -s NAME -c DIR [-e KEY=VALUE ...] COMMAND [ARG ...]
                                 runs COMMAND in DIR in the background, with the caller's environment and the -e
                                 values; its output goes to tmux/NAME.out, its pid to tmux/pids (the sandbox stops
                                 those before it deletes its folder). A NAME that still runs: "duplicate session"
    has-session -t [=]NAME       exit 0 while its command runs (or ended, with remain-on-exit on), else 1
    kill-session -t [=]NAME      stops its command (the whole process group)
    set-option -w -t [=]NAME: remain-on-exit on
                                 a command that ends leaves its session (a dead pane) until kill-session
    display-message -p -t [=]NAME: FORMAT
                                 FORMAT with #{pane_dead} (1 or 0), #{pane_dead_status} (the exit status) and
                                 #{pane_dead_signal} (always empty here)
    capture-pane -p -t [=]NAME: [-S -N]
                                 the session's output (as its screen), its input line ("❯ …") once something was
                                 typed into it, then tmux's "Pane is dead (status N, …)"
    send-keys -t [=]NAME[:] [-l] KEYS ...
                                 keys typed into a session that runs, else "can't find session": -l text goes into
                                 its input line, Enter sends that line (one JSON string per line in tmux/NAME.sent)
                                 and empties it; FAKE_TMUX_SWALLOW=N: the first N Enters of each line are taken as
                                 part of its paste, as Claude Code did with keys typed too fast
    load-buffer -b BUFFER FILE   the file's text into a buffer (tmux/buffer-BUFFER)
    paste-buffer [-p] [-d] -b BUFFER -t [=]NAME[:]
                                 the buffer into the session's input line, shown as Claude Code shows a long paste
                                 ("[Pasted text #1]"); -d deletes the buffer
    list-sessions -F FORMAT      the sessions' names, one per line
    show-environment -t [=]NAME VAR
                                 "VAR=value" of the -e values its new-session was given, else "unknown variable"
    list-panes -a -F FORMAT      one line per session (one pane each), FORMAT with #{session_name},
                                 #{session_created} (when new-session made it, in seconds) and #{pane_pid} (its
                                 command's wrapper)
    list-clients -t [=]NAME [-F FORMAT]
                                 one line per attach-session to NAME that still runs, else nothing
    rename-session -t [=]NAME NEW
                                 the session goes on as NEW (its output and exit status keep their files)
    [-u] attach-session -t [=]NAME
                                 the dashboard's terminal: on a terminal, says "attached to NAME (COLSxROWS)", each
                                 new size ("size COLSxROWS"), and each line typed ("got: LINE"); ends when the
                                 session does (or its input does): "can't find session" when it is not there
    -V                           the version
-L NAME before any of them: on the server NAME, whose sessions are apart from the default server's (-L default,
or no -L).
Every call is logged to $HOME/.fake-gh/tmux.log ({args without -L NAME, server: NAME or "", cwd}).
Commands may be chained in one call with a ";" argument, as in tmux.
FAKE_TMUX_FAILS=1 makes new-session fail. FAKE_TMUX_TOO_LONG=NAME makes new-session of session NAME alone fail with
tmux's "command too long" (a command over about 16 KB: trading #196 on 2026-10-09).
"""
import contextlib
import fcntl
import json
import os
import sys
import time

ROOT = os.path.join(os.environ.get("FAKE_GH_DIR") or os.path.join(os.path.expanduser("~"), ".fake-gh"), "tmux")
ARGS, SERVER = sys.argv[1:], ""
if ARGS[:1] == ["-L"]:                                 # a server of its own: its sessions apart from the default's
    SERVER, ARGS = ARGS[1], ARGS[2:]
if ARGS[:1] == ["-u"]:                                 # UTF-8 on the terminal: nothing to do here
    ARGS = ARGS[1:]
SESSIONS = os.path.join(ROOT, f"sessions-{SERVER}.json" if SERVER not in ("", "default") else "sessions.json")


def load():
    try:
        with open(SESSIONS) as source:
            return json.load(source)
    except (OSError, ValueError):
        return {}


@contextlib.contextmanager
def locked():
    """One writer of the sessions at a time: a paste next to a timer that starts another session loses neither."""
    with open(os.path.join(ROOT, ".lock"), "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield


WRITES = {"new-session", "kill-session", "rename-session", "set-option", "send-keys", "paste-buffer"}


def save(sessions):
    with open(SESSIONS + ".tmp", "w") as out:
        json.dump(sessions, out)
    os.replace(SESSIONS + ".tmp", SESSIONS)


def runs(pid):
    try:
        os.kill(pid, 0)
    except (ProcessLookupError, PermissionError):
        return False
    import subprocess
    state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return bool(state) and not state.startswith("Z")


def target():
    if "-t" not in ARGS:
        sys.exit("fake tmux: no -t")
    return ARGS[ARGS.index("-t") + 1].lstrip("=").rstrip(":")


def there(found):
    """A session that is still there: its command runs, or it ended and remain-on-exit keeps its pane."""
    return bool(found) and (runs(found["pid"]) or bool(found.get("remain")))


def status_of(name):
    """The exit status of a session's command, once it ended ("" before)."""
    try:
        with open(os.path.join(ROOT, f"{(load().get(name) or {}).get('file', name)}.status")) as source:
            return source.read().strip()
    except OSError:
        return ""


WRAP = ("import subprocess, sys\n"                     # runs the command and keeps its exit status, as a pane does
        "code = subprocess.run(sys.argv[2:]).returncode\n"
        "open(sys.argv[1], 'w').write(str(code))\n")


def new_session():
    args, env, name, where, given = ARGS[1:], dict(os.environ), None, os.getcwd(), {}
    while args and args[0].startswith("-"):
        flag = args.pop(0)
        if flag == "-s":
            name = args.pop(0)
        elif flag == "-c":
            where = args.pop(0)
        elif flag == "-e":
            key, _, value = args.pop(0).partition("=")
            env[key] = given[key] = value
        elif flag != "-d":
            sys.exit(f"fake tmux: unsupported new-session flag {flag}")
    sessions = load()
    if there(sessions.get(name)):
        sys.exit(f"duplicate session: {name}")
    if os.environ.get("FAKE_TMUX_FAILS") == "1":
        sys.exit("server exited unexpectedly")
    if os.environ.get("FAKE_TMUX_TOO_LONG") == name:
        sys.exit("command too long")
    file = name if not any(there(other) and other.get("file") == name for other in sessions.values()) \
        else f"{name}.{os.getpid()}"                    # a session renamed away still writes the name's files
    status = os.path.join(ROOT, f"{file}.status")
    if os.path.exists(status):
        os.remove(status)
    import subprocess
    with open(os.path.join(ROOT, f"{file}.out"), "a") as out:
        start = out.tell()
        child = subprocess.Popen([sys.executable, "-c", WRAP, status, *args], cwd=where, env=env, stdout=out,
                                 stderr=out, stdin=subprocess.DEVNULL, start_new_session=True)
    with open(os.path.join(ROOT, "pids"), "a") as pids:
        pids.write(f"{child.pid}\n")
    sessions[name] = dict({"pid": child.pid, "cwd": where, "command": args, "from": start, "created": int(time.time()),
                           "env": given},
                          **({"file": file} if file != name else {}))
    save(sessions)


def set_option():
    name, sessions = target(), load()
    if not there(sessions.get(name)):
        sys.exit(f"can't find session: {name}")
    if ARGS[-2:] == ["remain-on-exit", "on"]:
        sessions[name]["remain"] = True
        save(sessions)


def display():
    name = target()
    found = load().get(name)
    if not there(found):
        sys.exit(f"can't find session: {name}")
    gone = not runs(found["pid"])
    print(ARGS[-1].replace("#{pane_dead}", "1" if gone else "0")
          .replace("#{pane_dead_status}", status_of(name) if gone else "").replace("#{pane_dead_signal}", ""))


def capture():
    name = target()
    found = load().get(name)
    if not there(found):
        sys.exit(f"can't find session: {name}")
    with open(os.path.join(ROOT, f"{found.get('file', name)}.out"), errors="replace") as source:
        source.seek(found.get("from", 0))
        sys.stdout.write(source.read())
    if "input" in found:                               # Claude Code's input line, at the screen's foot
        print("\n❯ " + found["input"]["shown"])
    if not runs(found["pid"]):
        print("\n" * 5 + f"Pane is dead (status {status_of(name)}, Thu Oct  1 11:00:42 2026)")   # at the screen's foot


def buffer_path(name):
    return os.path.join(ROOT, f"buffer-{name}")


def load_buffer():
    name, path = ARGS[ARGS.index("-b") + 1], ARGS[-1]
    with open(path) as source, open(buffer_path(name), "w") as out:
        out.write(source.read())


def typed(text, shown):
    """Text into a running session's input line: what Enter sends, and what its screen shows."""
    name, sessions = target(), load()
    found = sessions.get(name)
    if not there(found) or not runs(found["pid"]):
        sys.exit(f"can't find session: {name}")
    line = found.setdefault("input", {"text": "", "shown": "", "pastes": 0, "swallowed": 0})
    line["text"] += text
    line["pastes"] += shown is None
    line["shown"] += f"[Pasted text #{line['pastes']}]" if shown is None else shown
    save(sessions)


def paste_buffer():
    name = ARGS[ARGS.index("-b") + 1]
    with open(buffer_path(name)) as source:
        text = source.read()
    typed(text, None)
    if "-d" in ARGS:
        os.remove(buffer_path(name))


def send_keys():
    name, sessions = target(), load()
    found = sessions.get(name)
    if not there(found) or not runs(found["pid"]):
        sys.exit(f"can't find session: {name}")
    keys = ARGS[ARGS.index("-t") + 2:]
    if keys[:1] == ["-l"]:
        return typed(" ".join(keys[1:]), " ".join(keys[1:]))
    line = found.get("input")
    if keys != ["Enter"] or not line or not line["text"]:
        return
    if line["swallowed"] < int(os.environ.get("FAKE_TMUX_SWALLOW") or 0):
        line["swallowed"] += 1                         # one more line of the paste: it stays in the input line
    else:
        with open(os.path.join(ROOT, f"{found.get('file', name)}.sent"), "a") as out:
            out.write(json.dumps(line["text"]) + "\n")
        found["input"] = {"text": "", "shown": "", "pastes": 0, "swallowed": 0}
    save(sessions)


def rename_session():
    name, sessions = target(), load()
    if not there(sessions.get(name)):
        sys.exit(f"can't find session: {name}")
    new = ARGS[-1]
    if there(sessions.get(new)):
        sys.exit(f"duplicate session: {new}")
    found = sessions.pop(name)
    sessions[new] = dict(found, file=found.get("file", name))
    save(sessions)


def kill_session():
    name, sessions = target(), load()
    found = sessions.pop(name, None)
    save(sessions)
    if not there(found):
        sys.exit(f"can't find session: {name}")
    import signal
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(found["pid"], sig)
        except ProcessLookupError:
            return
        end = time.time() + 3
        while time.time() < end and runs(found["pid"]):
            time.sleep(0.05)
        if not runs(found["pid"]):
            return


def attach():
    name = target()
    found = load().get(name)
    if not found or not runs(found["pid"]):
        sys.exit(f"can't find session: {name}")
    if not os.isatty(0):
        sys.exit("open terminal failed: not a terminal")
    with open(os.path.join(ROOT, "pids"), "a") as pids:       # stopped by the sandbox too
        pids.write(f"{os.getpid()}\n")
    with open(os.path.join(ROOT, "attached"), "a") as attached:   # the tests look whether it still runs
        attached.write(f"{os.getpid()}\n")
    with open(os.path.join(ROOT, "clients"), "a") as clients:      # list-clients
        clients.write(f"{name} {os.getpid()}\n")

    def say(text):
        os.write(1, f"[fake tmux] {text}\r\n".encode())

    def size():
        cols, rows = os.get_terminal_size(0)
        return f"{cols}x{rows}"
    import select
    import signal
    signal.signal(signal.SIGWINCH, lambda *_: say(f"size {size()}"))
    say(f"attached to {name} ({size()})")
    typed = b""
    while runs(found["pid"]):
        try:
            ready = select.select([0], [], [], 0.2)[0]
        except InterruptedError:
            continue
        if not ready:
            continue
        chunk = os.read(0, 1024)
        if not chunk:
            return
        typed += chunk
        while b"\n" in typed:
            line, typed = typed.split(b"\n", 1)
            say("got: " + line.decode("utf-8", "replace"))
    say("session ended")


def list_clients():
    """The attach-session calls to the target that still run, one line each."""
    try:
        with open(os.path.join(ROOT, "clients")) as clients:
            found = [line.split() for line in clients if line.strip()]
    except FileNotFoundError:
        found = []
    for name, pid in found:
        if name == target() and runs(int(pid)):
            print(f"client-{pid}")


def main():
    if not os.path.isdir(os.path.dirname(ROOT)):
        sys.exit(f"fake tmux: no {os.path.dirname(ROOT)}: run it through tests/sandbox.py or tests/run.sh")
    os.makedirs(ROOT, exist_ok=True)
    with open(os.path.join(os.path.dirname(ROOT), "tmux.log"), "a") as log:
        log.write(json.dumps({"args": sys.argv[3:] if SERVER else sys.argv[1:], "server": SERVER, "cwd": os.getcwd()})
                  + "\n")
    global ARGS
    every, ARGS = ARGS, []
    for arg in every + [";"]:                           # one command after another, as tmux runs a chain
        if arg != ";":
            ARGS.append(arg)
            continue
        command = ARGS[0] if ARGS else ""
        with locked() if command in WRITES else contextlib.nullcontext():
            run(command)
        ARGS = []


def has_session():
    if not there(load().get(target())):
        sys.exit(f"can't find session: {target()}")


def list_sessions():
    names = [name for name, found in load().items() if there(found)]
    if not names:
        sys.exit("no server running")
    print("\n".join(names))


def show_environment():
    found, key = load().get(target()), ARGS[-1]
    if not there(found):
        sys.exit(f"can't find session: {target()}")
    if key not in (found.get("env") or {}):
        sys.exit(f"unknown variable: {key}")
    print(f"{key}={found['env'][key]}")


def list_panes():
    found = {name: one for name, one in load().items() if there(one)}
    if not found:
        sys.exit("no server running")
    form = ARGS[ARGS.index("-F") + 1]
    for name, one in found.items():
        print(form.replace("#{session_name}", name).replace("#{session_created}", str(one.get("created") or 0))
              .replace("#{pane_pid}", str(one["pid"])))


COMMANDS = {"-V": lambda: print("tmux 3.5a"), "new-session": new_session, "has-session": has_session,
            "kill-session": kill_session, "rename-session": rename_session, "attach-session": attach, "attach": attach,
            "set-option": set_option, "display-message": display, "capture-pane": capture, "send-keys": send_keys,
            "load-buffer": load_buffer, "paste-buffer": paste_buffer, "list-clients": list_clients,
            "list-sessions": list_sessions, "ls": list_sessions, "list-panes": list_panes,
            "show-environment": show_environment}


def run(command):
    """One command of a chain (ARGS)."""
    if command not in COMMANDS:
        sys.exit(f"fake tmux: unsupported call: {' '.join(ARGS)}")
    COMMANDS[command]()
