#!/bin/bash
# setup.sh: this Mac ready to develop pr-watch from this clone (the maintainer, 2026-10-13: "what if I clone the main
# repo, how do I continue work"). After `git clone`; again at any time: it changes only what is
# missing or points elsewhere, and says what it did.
#   dev/setup.sh              every part below
#   dev/setup.sh <part>...    only those
# work    the work folders, together in pr-watch-work.noindex beside the clone (Spotlight skips a name ending in
#         .noindex), pr-watch-work a link to it (PR_WATCH_WORK names another place), each a
#         worktree of this clone at origin/main: dev, bugs, testfix, refactor, fix, bugfix, testfix-fix, refactor-fix, park, park-bugs,
#         park-testfix, release, ship, test. The tools runner makes pr-watch-work/tools afresh for each of its items.
#         And dev/queue, the queue's item files: the worktree of the branch `queue` (run-queue.sh queuedir ensure).
# state   dev/state/ given the defaults in dev/defaults/ (gate.json, sessions.json) where it has none. A
#         Mac whose runner never ran also gets STOPPED: its runner waits for Start on the dev board, since another Mac
#         may run the queue now and the two take no turns yet.
# agent   the LaunchAgent local.pr-watch-runner: at login `run-queue.sh boot`, which starts the runners unless you
#         stopped them; this shell's PATH, so it finds node, tmux, gh and claude
# board   the dev board: node 22.18 or newer, TypeScript's tsc, one link for each skill folder of dev/skills/, and the board's window built (board-window/, cargo)
# hooks   the dev session's hooks in the clone's .claude/settings.local.json: the usage gate before a workflow, the
#         guard (dev-guard) before a tool call, the topic check, the session size reminder, the open topics at a new chat and after /clear, the settle mod (/clear and resume after /settle), the open-choice check (dev-open-question), and the runner's commands allowed
# memory  Claude's memory notes for this clone: ~/.claude/projects/<the clone's path>/memory, a link to dev/memory
# githooks core.hooksPath at state/git-hooks, for every worktree: links to dev-git-hook (Rust, build it with the board part):
#         pre-commit refuses personal and company strings (tests/strings.sh), commit-msg drops Claude's
#         Co-Authored-By and footer, pre-push holds a push to main while the ship lock is held, post-merge runs the
#         "Live after dev/setup.sh <parts>" parts of pulled commits (log: state/live-after.log)
# rust    Rust (rustup, the minimal profile, both Mac targets): bin/prw, PR Watch's own commands in Rust, is built with it
# mirror  where origin has a second push address on github.com (the personal copy), git config prwatch.afterRelease
#         dev/release-mirror.sh, so bin/release.sh copies each release there; run once when set, to catch up
# sonar   SonarQube for the releases' scan: the sonar CLI linked in ~/.local/bin, host.docker.internal in /etc/hosts,
#         Docker, the server at localhost:9000 and the CLI's login; it prints what is missing and runs no sudo and no login
# ci      the three systems' runners for the github.com copy (.github/workflows/rust.yml): Actions on there, a macOS runner
#         in ~/actions-runner-prw and a Linux runner in Docker (prw-linux-runner), each only when not there yet; the
#         Windows PC's runner is set up by hand (README.md)
# macos   times the first start of a tiny new program; over 1 s, one line says to add your terminal under System Settings
#         › Privacy & Security › Developer Tools (no script can); it never fails setup
# check   gh logged in to origin's host, Claude Code logged in; for each one missing, the one command that fixes it
set -u
T=$(cd "$(dirname "$0")" && pwd -P)      # the tools root: the clone's dev/
REPO=$(dirname "$T")                     # the clone
WORK=${PR_WATCH_WORK:-$(dirname "$REPO")/pr-watch-work}   # the link; the folders are really in $WORK.noindex
FOLDERS="dev bugs testfix refactor fix bugfix testfix-fix refactor-fix park park-bugs park-testfix release ship test"
AGENT=local.pr-watch-runner
PLIST="$HOME/Library/LaunchAgents/$AGENT.plist"
PARTS="work state agent board hooks memory githooks rust mirror sonar ci macos check"
missing=""                               # what this Mac still needs: one command a line

say() { echo "  $*"; }
need() { missing="$missing$1"$'\n'; }

[ -d "$REPO/.git" ] || { echo "setup.sh: $REPO is not a clone's own folder (its .git is no folder): run it in the clone, not a worktree"; exit 2; }
for part in "$@"; do case " $PARTS " in *" $part "*) ;; *) sed -n '2,34p' "$0"; exit 2 ;; esac; done
picked=${*:-$PARTS}
[ -e "$T/state/queue.log" ] && ran_before=1 || ran_before=""     # before the work folders: ensuring dev/queue may write to it

# Spotlight indexed the builds' and tests' files (2026-10-19: disk at 590 MB/s): the folders live in <WORK>.noindex, WORK
# is a link to it. A real WORK folder is moved once, while no runner builds (STOPPED, or a Mac that never ran them).
noindex() {
  local real="$WORK.noindex"
  if [ -L "$WORK" ]; then
    if [ "$(readlink "$WORK")" = "$real" ]; then return 0; fi
    say "pr-watch-work: a link elsewhere ($(readlink "$WORK")): left as it is"; return 0
  fi
  if [ -d "$WORK" ]; then
    if [ -e "$real" ]; then say "pr-watch-work: $real is there too: left as it is, merge them by hand"; return 1; fi
    if [ ! -e "$T/state/STOPPED" ] && [ -e "$T/state/queue.log" ]; then
      say "pr-watch-work: moves at the next setup.sh with the runners stopped"; return 1
    fi
    mv "$WORK" "$real" || { say "pr-watch-work: the move failed"; return 1; }
    ln -s "$real" "$WORK"
    local wt
    for wt in "$real"/*/; do [ -e "${wt}.git" ] && git -C "$REPO" worktree repair "${wt%/}" >/dev/null 2>&1; done
    say "pr-watch-work: moved to $real, with a link in its place"
    return 0
  fi
  mkdir -p "$real" && ln -s "$real" "$WORK" && say "pr-watch-work: made in $real, with a link"
}

work() {
  echo "Work folders, in $WORK"
  noindex || return 0
  git -C "$REPO" fetch -q origin 2>/dev/null || say "no fetch from origin (offline?): the folders start at the origin/main this clone has"
  local name dir
  for name in $FOLDERS; do
    dir="$WORK/$name"
    if [ -e "$dir/.git" ]; then say "$name: there"; continue; fi
    if [ -e "$dir" ] && [ -n "$(ls -A "$dir" 2>/dev/null)" ]; then say "$name: a folder that is no worktree is in the way: left as it is"; continue; fi
    mkdir -p "$WORK"
    if git -C "$REPO" worktree add -q --detach "$dir" origin/main 2>/dev/null; then say "$name: made"
    else say "$name: not made (git worktree add failed); the runner makes it when it first needs it"; fi
  done
  . "$T/runner/ts.sh"
  if run_node queuedir ensure 2>/dev/null; then say "dev/queue: the worktree of branch queue"
  else say "dev/queue: not made (git could not; see state/queue.log); the runner makes it when it first needs it"; fi
}

state() {
  echo "Runner state, in $T/state"
  mkdir -p "$T/state"
  local fresh="" name
  [ -n "$ran_before" ] || fresh=1                 # this Mac's runner never ran
  for name in gate.json sessions.json; do
    if [ -e "$T/state/$name" ]; then say "$name: there"; else cp "$T/defaults/$name" "$T/state/$name"; say "$name: the default"; fi
  done
  if [ -n "$fresh" ] && [ ! -e "$T/state/STOPPED" ]; then
    printf '%s after\nended %s\n' "$(date +%Y-%m-%dT%H:%M:%S)" "$(date +%Y-%m-%dT%H:%M:%S)" > "$T/state/STOPPED"
    say "STOPPED: this Mac's runner waits for Start on the dev board (run-queue.sh start)"
  fi
}

agent() {
  echo "LaunchAgent $AGENT"
  local want tmp
  tmp=$(mktemp "${TMPDIR:-/tmp}/pr-watch-agent.XXXXXX")
  /usr/bin/python3 - "$AGENT" "$T" "$PATH" > "$tmp" <<'EOF'
import plistlib, sys
label, tools, path = sys.argv[1:4]
plistlib.dump({"Label": label, "ProgramArguments": ["/bin/bash", tools + "/run-queue.sh", "boot"],
               "EnvironmentVariables": {"PATH": path}, "RunAtLoad": True,
               "StandardOutPath": tools + "/state/boot.log", "StandardErrorPath": tools + "/state/boot.log"},
              sys.stdout.buffer)
EOF
  if cmp -s "$tmp" "$PLIST" && launchctl print "gui/$(id -u)/$AGENT" >/dev/null 2>&1; then
    say "there, runs $T/run-queue.sh boot"; rm -f "$tmp"; return
  fi
  mkdir -p "$(dirname "$PLIST")" "$T/state"
  launchctl bootout "gui/$(id -u)/$AGENT" 2>/dev/null
  mv "$tmp" "$PLIST"
  if launchctl bootstrap "gui/$(id -u)" "$PLIST" 2>/dev/null; then say "loaded: runs $T/run-queue.sh boot at login, and now"
  else say "written to $PLIST, not loaded"; need "launchctl bootstrap gui/$(id -u) $PLIST"; fi
}

# $REPO/.claude/skills/<name> a link to <target>; a link already right is said so. A real folder of a skill is moved
# into dev/skills/ when it has none of that name, else its newer or missing files are merged there (rsync -u) and the
# link replaces it (the maintainer, 2026-10-27: "yes, both"); any other folder is left as it is
link_skill() {
  local name=$1 target=$2 what=$3 link="$REPO/.claude/skills/$1"
  if [ -L "$link" ] && [ "$(readlink "$link")" = "$target" ]; then say "$what: $link -> $target"; return; fi
  if [ -e "$link" ] && [ ! -L "$link" ]; then
    if [ "$what" = skill ] && [ ! -e "$target" ]; then mv "$link" "$target" && say "$what: $link moved into $target"
    elif [ "$what" = skill ]; then
      rsync -au "$link/" "$target/" && rm -rf "$link" && say "$what: $link merged into $target"
      [ -e "$link" ] && { say "$what: $link not merged: left as it is"; return; }
    else say "$what: $link is a folder of its own: left as it is"; return; fi
  fi
  mkdir -p "$(dirname "$link")"
  [ -L "$link" ] && say "$what: $link pointed at $(readlink "$link")"
  ln -sfn "$target" "$link" && say "$what: $link -> $target (a new Claude Code session in the clone loads it)"
}

board() {
  echo "Dev board"
  . "$T/runner/ts.sh"
  if node=$(find_node); then say "node: $node ($("$node" --version))"; else say "node: none that runs .ts files (22.18 or newer)"; need "brew install node"; fi
  if command -v tsc >/dev/null; then say "tsc: $(tsc --version)"; else say "tsc: none (the board's type check needs it)"; need "npm install -g typescript"; fi
  # the old plugin's links go, because /devboard is now a skill
  local d old
  for old in "$HOME/.claude/skills/devboard" "$REPO/.claude/skills/devboard"; do
    if [ -L "$old" ] && [ "$(readlink "$old")" = "$T/devboard" ]; then rm -f "$old"; say "plugin: $old removed (/devboard is gone)"; fi
  done
  # the clone's own skills (ux-check, progress) live in dev/skills/, in git (the maintainer, 2026-10-23: "you're the boss")
  # (a real folder of ux-check or progress in the clone moves there first, when dev/skills has none of its name)
  local names="ux-check progress"
  for d in "$T"/skills/*/; do [ -d "$d" ] && case " $names " in *" $(basename "$d") "*) ;; *) names="$names $(basename "$d")";; esac; done
  for d in $names; do { [ -d "$T/skills/$d" ] || [ -d "$REPO/.claude/skills/$d" ]; } && link_skill "$d" "$T/skills/$d" skill; done
  mkdir -p "$REPO/.git/info"
  grep -qxF '/.claude/skills/' "$REPO/.git/info/exclude" 2>/dev/null || echo '/.claude/skills/' >> "$REPO/.git/info/exclude"   # not for git
  # the board's window, the Rust program the Devboard app opens (board-window/, never shipped): built here, so it starts at once
  local cargo="$HOME/.cargo/bin/cargo"
  if [ ! -x "$cargo" ]; then say "window: no cargo yet"; need "dev/setup.sh rust, then dev/setup.sh board"
  elif "$cargo" build --release --manifest-path "$T/board-window/Cargo.toml" >/dev/null 2>&1; then say "window: prw-dev built"
  else say "window: the build failed"; need "$cargo build --release --manifest-path $T/board-window/Cargo.toml"; fi
}

hooks() {
  echo "Hooks of the dev session, in $REPO/.claude/settings.local.json"
  mkdir -p "$REPO/.claude"
  /usr/bin/python3 - "$REPO/.claude/settings.local.json" "$T" <<'EOF'
import json, os, sys
path, tools = sys.argv[1:3]
try:
    settings = json.load(open(path))
except (OSError, ValueError):
    settings = {}
before = json.dumps(settings, sort_keys=True)
hooks = settings.setdefault("hooks", {})
TOPIC_CHECK = ("echo 'Topic check: is this message about another thing than the topic in hand (a new bug, screen, setting or "
               "question), even without the word topic? Then run /settle first and carry the message word for word.'")

def put(event, matcher, scripts, command, timeout):
    """One hook of ours: a hook naming that script (here or in another folder; its Python file before the dev side
    was TypeScript, 2026-10-23) is replaced, none is added."""
    entries = hooks.setdefault(event, [])
    for entry in entries:
        for hook in entry.get("hooks", []):
            if any(s in hook.get("command", "") for s in scripts):
                hook.update({"type": "command", "command": command, "timeout": timeout})
                if matcher:
                    entry["matcher"] = matcher
                return
    entry = {"hooks": [{"type": "command", "command": command, "timeout": timeout}]}
    if matcher:
        entry = {"matcher": matcher, **entry}
    entries.append(entry)

def drop(event, scripts):
    """A hook of ours naming one of the scripts is removed, and its entry once empty."""
    for entry in hooks.get(event, []):
        entry["hooks"] = [h for h in entry.get("hooks", []) if not any(s in h.get("command", "") for s in scripts)]
    hooks[event] = [e for e in hooks.get(event, []) if e["hooks"]]

put("PreToolUse", "Workflow", ("usage/usage.py --gate", "run-queue.sh usage --gate"), f"{tools}/run-queue.sh usage --gate", 120)
put("PreToolUse", "Bash|Glob|Edit|Write|Agent|AskUserQuestion|SendMessage", ("dev-guard",), f"{tools}/board-window/target/release/dev-guard", 10)
put("UserPromptSubmit", None, ("hooks/session-size-reminder.py", "run-queue.sh session-size-reminder"),
    f"{tools}/run-queue.sh session-size-reminder", 10)
put("UserPromptSubmit", None, ("Topic check:",), TOPIC_CHECK, 5)
drop("UserPromptSubmit", ("board-window topics prompt", "prw-dev topics prompt"))   # a prompt never renames the chat (2026-11-06)
put("SessionStart", "startup|clear", ("hooks/resume-after-clear.py", "run-queue.sh resume-after-clear", "board-window topics start", "prw-dev topics start"),
    f"{tools}/board-window/target/release/prw-dev topics start {tools}", 10)
drop("Stop", ("board-window settle stop", "prw-dev settle stop"))   # the settle mod runs it now
put("Stop", None, ("dev-open-question",), f"{tools}/board-window/target/release/dev-open-question", 10)
settings.setdefault("extraKnownMarketplaces", {})["pr-watch-tools"] = {"source": {"source": "directory", "path": tools}}
settings.setdefault("enabledPlugins", {})["settle-mod@pr-watch-tools"] = True   # the settle mod, in this clone only
allow = settings.setdefault("permissions", {}).setdefault("allow", [])
for rule in (f"Edit({tools}/**)", f"Bash({tools}/run-queue.sh:*)"):
    if rule not in allow:
        allow.append(rule)
if json.dumps(settings, sort_keys=True) == before:
    print("  there")
else:
    with open(path + ".tmp", "w") as out:
        json.dump(settings, out, indent=2)
        out.write("\n")
    os.replace(path + ".tmp", path)
    print("  written: the usage gate, the dev guard, the session size reminder, the topic check, the open topics at a new chat and after /clear, the settle mod, the open-choice check, the runner's commands allowed")
EOF
}

memory() {
  local key folder
  key=$(printf '%s' "$REPO" | sed 's/[^A-Za-z0-9]/-/g')
  folder="$HOME/.claude/projects/$key/memory"
  echo "Memory notes, $folder"
  if [ -L "$folder" ] && [ "$(readlink "$folder")" = "$T/memory" ]; then say "-> $T/memory"
  elif [ -e "$folder" ] && [ ! -L "$folder" ]; then say "a folder of its own with notes: left as it is (the cutover moves this Mac's)"
  else
    mkdir -p "$(dirname "$folder")"
    ln -sfn "$T/memory" "$folder" && say "-> $T/memory"
  fi
}

githooks() {
  echo "Git hooks, core.hooksPath"
  local said
  # run-queue.sh builds the program first, so the links point at a build that has every hook (post-merge too)
  if said=$("$T/run-queue.sh" git-hooks 2>&1); then say "$said"
  else say "$said"; need "dev/setup.sh board, then dev/setup.sh githooks"; fi
}

NEXTEST=0.9.150                                    # the pinned cargo-nextest, a prebuilt binary

rust() {
  echo "Rust"
  local cargo=${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}
  if [ -x "$cargo" ]; then say "cargo: there"
  elif curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path >/dev/null 2>&1; then say "cargo: installed by rustup, in $HOME/.cargo/bin"
  else say "cargo: rustup failed (offline?)"; need "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path"; return; fi
  local bin; bin=$(dirname "$cargo")
  if "$bin/cargo-nextest" --version 2>/dev/null | grep -q "$NEXTEST"; then say "nextest: $NEXTEST"
  elif curl -LsSf "https://get.nexte.st/$NEXTEST/mac" | tar zxf - -C "$bin" 2>/dev/null; then say "nextest: $NEXTEST, in $bin"
  else say "nextest: not installed"; need "curl -LsSf https://get.nexte.st/$NEXTEST/mac | tar zxf - -C $bin"; fi
  if "$(dirname "$cargo")/rustup" target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1; then say "targets: aarch64-apple-darwin and x86_64-apple-darwin"
  else say "targets: not added"; need "$(dirname "$cargo")/rustup target add aarch64-apple-darwin x86_64-apple-darwin"; fi
}

mirror() {
  echo "Personal copy, prwatch.afterRelease"
  local step=dev/release-mirror.sh
  if ! git -C "$REPO" remote get-url --push --all origin 2>/dev/null | grep -q '^https://github.com/'; then
    say "origin has no second push address on github.com: nothing to set"
  elif [ "$(git -C "$REPO" config --get prwatch.afterRelease)" = "$step" ]; then say "$step"
  else
    git -C "$REPO" config prwatch.afterRelease "$step" && say "$step (set); catching up:"
    (cd "$REPO" && bash "$step" 2>&1 | sed 's/^/    /') || say "the catch-up failed: run $step"
  fi
}

# The sudo and the login are the maintainer's: a sudo asks for a password and the login opens a browser (README.md,
# "SonarQube")
sonar() {
  echo "SonarQube"
  local cli="$HOME/.local/share/sonarqube-cli/bin/sonar"
  if [ ! -x "$cli" ]; then say "sonar CLI: not installed"; need "install the sonar CLI (README.md, SonarQube), then dev/setup.sh sonar"; return
  elif [ "$(readlink "$HOME/.local/bin/sonar")" = "$cli" ]; then say "sonar CLI: linked in ~/.local/bin"
  else mkdir -p "$HOME/.local/bin" && ln -sfn "$cli" "$HOME/.local/bin/sonar" && say "sonar CLI: linked in ~/.local/bin"; fi
  if grep -q 'host.docker.internal' /etc/hosts; then say "host.docker.internal: in /etc/hosts"
  else say "host.docker.internal: not in /etc/hosts"; need "echo '127.0.0.1 host.docker.internal' | sudo tee -a /etc/hosts"; fi
  if ! command -v docker >/dev/null; then say "Docker: not installed"; need "install Docker Desktop, then dev/setup.sh sonar"; return; fi
  if curl -sf http://localhost:9000/api/system/status | grep -q '"UP"'; then say "server: up at localhost:9000"
  else say "server: not up at localhost:9000"
    need "docker run -d --name sonarqube --restart unless-stopped -p 9000:9000 sonarqube:community"; return; fi
  if "$cli" auth status >/dev/null 2>&1; then say "login: ok"
  else say "login: not logged in"; need "sonar auth login --server http://host.docker.internal:9000 && sonar integrate claude --non-interactive"; fi
}

ci() {
  echo "Runners for the three systems"
  local copy=st4s1k/pr-watch dir="$HOME/actions-runner-prw" token host
  export GH_HOST=github.com
  command -v gh >/dev/null && gh auth status >/dev/null 2>&1 || { say "gh: not logged in to github.com"; need "gh auth login --hostname github.com"; return; }
  gh api -X PUT "repos/$copy/actions/permissions" -F enabled=true -f allowed_actions=all >/dev/null 2>&1 \
    && say "Actions: on for $copy" || { say "Actions: could not be turned on for $copy"; need "turn Actions on in $copy's settings"; return; }
  host=$(hostname -s)
  if [ -x "$dir/svc.sh" ]; then say "macOS runner: there ($dir)"
  elif token=$(gh api -X POST "repos/$copy/actions/runners/registration-token" --jq .token 2>/dev/null) && [ -n "$token" ]; then
    mkdir -p "$dir" && (cd "$dir" \
      && url=$(gh api repos/actions/runner/releases/latest --jq '.assets[].browser_download_url | select(test("osx-arm64-[0-9.]+tar[.]gz$"))' | head -1) \
      && curl -sSfL "$url" | tar xz \
      && ./config.sh --unattended --url "https://github.com/$copy" --token "$token" --labels macOS --name "$host-macos" >/dev/null \
      && ./svc.sh install >/dev/null && ./svc.sh start >/dev/null) \
      && say "macOS runner: installed as a service in $dir" || { say "macOS runner: failed"; need "dev/setup.sh ci"; }
  else say "macOS runner: no registration token"; need "gh auth refresh -h github.com -s repo"; fi
  if ! command -v docker >/dev/null; then say "Linux runner: Docker not installed"; need "install Docker Desktop, then dev/setup.sh ci"
  elif docker container inspect prw-linux-runner >/dev/null 2>&1; then say "Linux runner: there (prw-linux-runner)"
  elif token=$(gh api -X POST "repos/$copy/actions/runners/registration-token" --jq .token 2>/dev/null) && [ -n "$token" ]; then
    docker run -d --restart unless-stopped --name prw-linux-runner -e REPO_URL="https://github.com/$copy" -e RUNNER_TOKEN="$token" \
      -e RUNNER_SCOPE=repo -e LABELS=linux -e DISABLE_AUTOMATIC_DEREGISTRATION=true -e CONFIGURED_ACTIONS_RUNNER_FILES_DIR=/runner/data -v prw-linux-runner:/runner/data \
      myoung34/github-runner:latest >/dev/null && say "Linux runner: started in Docker (prw-linux-runner)" \
      || { say "Linux runner: failed"; need "dev/setup.sh ci"; }
  else say "Linux runner: no registration token"; need "gh auth refresh -h github.com -s repo"; fi
}

# macOS checks each new program at its first start (syspolicyd) unless the terminal is under Developer Tools; the
# maintainer, 2026-11-02: Rust ships waited an hour, a listed Ghostty started a new program in 0.13 s. PRW_FIRST_START_MS
# stands in for the timing (the tests); the wait stops at 5 s.
macos() {
  echo "macOS first-start check"
  local ms=${PRW_FIRST_START_MS:-} dir
  if [ -z "$ms" ]; then
    command -v cc >/dev/null || { say "no compiler: not timed"; return; }
    dir=$(mktemp -d) || return
    echo 'int main(void){return 0;}' > "$dir/t.c"
    cc -o "$dir/t" "$dir/t.c" 2>/dev/null && ms=$(perl -MTime::HiRes=time -e '$SIG{ALRM}=sub{print 5000; exit}; alarm 5; $s=time; system($ARGV[0]); printf "%d", (time-$s)*1000' "$dir/t" 2>/dev/null)
    rm -rf "$dir"
    [ -n "$ms" ] || { say "not timed"; return; }
  fi
  if [ "$ms" -gt 1000 ]; then
    say "macOS checks each new program before it starts ($((ms / 1000)) s): add your terminal under System Settings › Privacy & Security › Developer Tools"
  else say "new programs start at once ($ms ms)"; fi
  macos_tmux
}

# The runners run in a tmux server the LaunchAgent starts, not under the terminal, so the terminal's listing does not
# cover them (2026-11-04: a 1-line program took over 90 s there). Times a new program run by that server (tmux
# run-shell); PRW_FIRST_START_TMUX_MS stands in for it (the tests). No server running: not timed.
macos_tmux() {
  local ms=${PRW_FIRST_START_TMUX_MS:-} dir
  if [ -z "$ms" ]; then
    command -v cc >/dev/null && tmux has-session 2>/dev/null || return 0
    dir=$(mktemp -d) || return 0
    echo 'int main(void){return 0;}' > "$dir/t.c"
    cc -o "$dir/t" "$dir/t.c" 2>/dev/null && ms=$(perl -MTime::HiRes=time -e '$SIG{ALRM}=sub{print 5000; exit}; alarm 5; $s=time; system("tmux", "run-shell", $ARGV[0]); printf "%d", (time-$s)*1000' "$dir/t" 2>/dev/null)
    rm -rf "$dir"
    [ -n "$ms" ] || return 0
  fi
  if [ "$ms" -gt 1000 ]; then
    say "the runners' tmux waits $((ms / 1000)) s for a new program: list /bin/bash and the tmux program under System Settings › Privacy & Security › Developer Tools (your choice)"
  else say "new programs start at once in the runners' tmux ($ms ms)"; fi
}

check() {
  echo "Logins"
  local origin host
  origin=$(git -C "$REPO" remote get-url origin 2>/dev/null) || origin=""
  host=$(printf '%s' "$origin" | sed -E 's#^[a-z+]+://([^@/]*@)?##; s#^[^@/]*@##; s#[:/].*##')
  if [ -z "$host" ]; then say "gh: no origin to log in to"
  elif ! command -v gh >/dev/null; then say "gh: not installed"; need "brew install gh"
  elif gh auth status --hostname "$host" >/dev/null 2>&1; then say "gh: logged in to $host"
  else say "gh: not logged in to $host"; need "gh auth login --hostname $host"; fi
  if ! command -v claude >/dev/null; then say "Claude Code: not installed"; need "curl -fsSL https://claude.ai/install.sh | bash"
  elif claude auth status 2>/dev/null | grep -q '"loggedIn": *true'; then say "Claude Code: logged in"
  else say "Claude Code: not logged in"; need "claude auth login"; fi
}

for part in $picked; do $part; done
if [ -n "$missing" ]; then
  echo "Still needed on this Mac, one command each:"
  printf '%s' "$missing" | sed 's/^/  /'
  exit 1
fi
echo "Ready: open Claude Code in $REPO."
