#!/bin/bash
# Takes the docs' pictures of the dashboard, each of its parts, its menu-bar panel and the setup page, in the Spring
# Night theme (a dark one), from the test fixtures (tests/fixtures/default: acme/api and acme/web, reviewed by
# octo-reviewer).
# bin/release.sh runs it before each release commit, with the version it releases, and make-theme-preview.sh, which
# cuts docs/using/themes/themes.png from the shots this takes with --themes.
#   docs/development/make-screenshots.sh [--version vX.Y.Z] [out-dir]
#                             default: each picture into the folder of the doc that shows it (docs/<doc>/ or
#                             docs/<doc>/<part>/, where it is already; a new settings-<section>.png in
#                             docs/configuration/<section>/, a new <part>.png or <part>-<what>.png in
#                             docs/using/<part>/, another new one in docs/using/), and the newest release tag here
#     dashboard-all.png       1240 wide, as tall as the page (about 1080): All, with Your turn, Reviewing now
#                                        (its step and what it waits for), Author's turn, Quiet, Repos and Recent
#     dashboard-tab.png       1240x760   one repo's tab (api)
#     header.png              1240 wide: the header row
#     header-check-menu.png   1240 wide: the same with the picker's menu open
#     header-check-steps.png  1240 wide: the same with the status's panel open: the check's four steps
#     repos.png, recent.png   Repos and Recent alone, as the side column draws them
#     tour.png                1240x900   the tour at its stop on a card
#     settings-<section>.png  1240 wide, as tall as the section: each section of ⚙ Settings (SECTIONS on the page,
#                                        opened with #settings/<id>; <section> is its name: repos-and-rules), with a
#                                        group and a rule in Repos & rules, into docs/configuration/<section>/;
#                                        nothing of the page behind the sheet, so they change only with Settings
#     settings-new-rule.png   1240 wide: Repos & rules with a rule being made, before Save
#     errors.png              1240x900   Errors with two records (a warning, an error) and the health check; as
#                                        with Settings, nothing of the page behind it
#     activity.png            1240x900   the Logs sheet at Activity, nothing of the page behind it
#     logs.png                1240x900   the Logs sheet at Events, nothing of the page behind it
#     my-prs.png              My PRs alone: your own api #199 with a private review, two findings open, the thread of
#                                        your session and the review under one
#     my-prs-chat.png         A ticket's chat with a criterion quoted above its box (Ask ›), from the gallery
#     cards.png               the PR column alone, with background reviews on: Go first, Queued, the pills
#     review-queue.png        the Review queue alone: a Review now, a new PR, your own in private
#     phone.png               390x844    the dashboard on a phone
#     new-ticket.png          New ticket's chat, a draft, and the preview above its box, from the gallery (a phone's width)
#     ticket-needed.png       A ticket is needed alone, with its three buttons, from the gallery
#     my-prs-tickets.png      A ticket with one PR as one card, and a story with two, from the gallery
#     my-prs-map.png          A card's Map: "Where it is", a PR that waits for GitHub, from the gallery
#     my-tickets-map.png      A ticket's Map: "Where it is", a ticket at Building, from the gallery
#     cards-map.png           A teammate's PR's Map: "Where it is", a reviewed PR at Approved, from the gallery
#     my-tickets.png          A story's card opened on My tickets, a subtask expanded, from the gallery
#     questions-for-others.png  Questions for others alone: a question that blocks, opened, with its copies and the
#                                        answer box, from the gallery
#     menu-bar-panel.png      300 wide, as tall as the panel: the desktop app's menu-bar panel (/panel), its tiles
#                                        and the Your turn rows
#     menu-bar-panel-states.png  1100 wide: every state of the panel on one sheet, numbered, with a caption each:
#                                        empty, each tile picked, Errors inside it, the Shut down question, Manual,
#                                        shut down
#     dashboard-update.png    1240x1000  the update dialog: the next release (a fixture), what changed, Update now
#     updates-whats-new.png   1240x1000  What's new as it opens after an update: the newest release in CHANGELOG.md
#     update-jobs.png         the dialog alone: Update asks first while a review runs on what the release changes
#     setup-wizard.png        1100x760   a first setup's step 2, You & repos, with acme/api and acme/web ticked
#     setup-extras.png        1100 wide  the setup's Extras step: the two new rows, the board's preview under its words
#     skill-how-it-works.png  1100x760   "How it works" over the page: ticket-workflow's steps, the first one's text
#     ticketboard-preview.png 700 wide   the ticket board's pane on its fixture (node, plugins/ticketboard/ticketboard/
#                                        tools/preview.mjs; kept as it is without node); also the Extras row's picture
#   docs/development/make-screenshots.sh [--version vX.Y.Z] --themes light,dark,... out-dir
#                             instead: the dashboard's top, 1240x900, in each of these themes (<id>.png)
# The header shows the version, as a release shows it (v1.2.0): never a commit; each picture written is printed with
# the version its header shows ("wrote .../dashboard-all.png (header v1.2.0)"). A run gives the same files again
# when nothing on the pages changed (a new version changes only the ones with the header), so a release commits only the
# pictures that did: the fixtures count back from the minute the run starts (AT), what the run writes is dated at
# AT, the page's clock stays 20 s after it (as the watcher and the dashboard see it: PR_WATCH_NOW), in a time zone
# where AT is 14:30, the next release is dated the same day every time, and Chrome draws without the GPU (with it,
# a rounded corner can come out a shade apart).
# How: a sandbox (tests/sandbox.py: a throwaway HOME, the fake gh and the fake launchctl, so nothing reaches GitHub
# or launchd) holds this copy's runtime files as the desktop app holds them (its VERSION file is the version shown;
# its releases are the fake gh's list), with the fixture repos and review state. The setup page comes first, before
# anything is installed; then the install, one watcher cycle and the dashboard. Headless Chrome (tests/browser.py:
# its own profile folder in the sandbox, a mock keychain and basic password storage, so macOS never asks for the
# keychain) opens each page at device scale 1 and waits until it is still: fonts loaded, the page's clock stopped
# (so the 1 s tick draws the same), no toast. A page not in its theme, or without the version in its header, stops
# it. The sandbox's folder shows as ~. No image libraries. Needs Google Chrome (CHROME=/path/to/chrome for another
# one).
set -euo pipefail
cd "$(dirname "$0")/../.." || exit 1
PY=/usr/bin/python3
VERSION=""; THEMES=""; OUT=""
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION=${2:?--version needs vX.Y.Z}; shift ;;
    --themes) THEMES=${2:?--themes needs light,dark,...}; shift ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    -*) echo "unknown option $1 (see docs/development/make-screenshots.sh --help)"; exit 2 ;;
    *) OUT=$1 ;;
  esac
  shift
done
[ -n "$VERSION" ] || VERSION=$(git tag --list 'v*' --merged HEAD --sort=-v:refname \
  | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1 || true)
[[ "$VERSION" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "no version: --version vX.Y.Z"; exit 2; }
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
[ -x "$chrome" ] || { echo "no Chrome at $chrome (set CHROME=...)"; exit 1; }
if [ -z "$OUT" ]; then                                 # into the docs: taken into a temp folder, then each to its doc
  [ -z "$THEMES" ] || { echo "--themes needs an out-dir"; exit 2; }
  best=""
  work=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-pictures.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  CHROME=$chrome docs/development/make-screenshots.sh --version "$VERSION" "$work"
  for png in "$work"/*.png; do
    name=${png##*/}; section=${name#settings-}; section=docs/configuration/${section%.png}
    home=$(ls docs/*/"$name" docs/*/*/"$name" 2>/dev/null | head -1 || true)   # bin/release.sh puts them by the same rule
    [ -n "$home" ] || { [[ $name == settings-* ]] && [ -d "$section" ] && home=$section/$name; } || true
    if [ -z "$home" ]; then                            # <part>.png or <part>-<what>.png: the longest part that fits
      for folder in docs/using/*/; do
        part=${folder%/}; part=${part##*/}
        [[ $name == "$part.png" || $name == "$part"-* ]] && [ ${#part} -gt ${#best} ] && best=$part
      done
      [ -z "${best:-}" ] || home=docs/using/$best/$name; best=""
    fi
    home=${home:-docs/using/$name}
    cp "$png" "$home"; echo "put $home"
    if [ "$name" = ticketboard-preview.png ]; then mkdir -p dashboard/img; cp "$png" dashboard/img/; echo "put dashboard/img/$name"; fi   # the setup's Extras row shows it
  done
  exit 0
fi
mkdir -p "$OUT"
CHROME=$chrome exec "$PY" - "$VERSION" "$(cd "$OUT" && pwd)" "$THEMES" << 'PY'
import base64, json, os, re, shutil, subprocess, sys, time
from datetime import datetime, timedelta, timezone

version, out, themes = sys.argv[1], sys.argv[2], [theme for theme in sys.argv[3].split(",") if theme]
REPO = os.getcwd()
sys.path.insert(0, os.path.join(REPO, "tests"))
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

PY = "/usr/bin/python3"
RUNTIME = ["bin", "dashboard", "launchd", "skills", "presets", "support.json", "config.example.json", "CHANGELOG.md",
           "install.sh", "uninstall.sh"]                 # what bin/build-app.sh puts in the app
AT = datetime.now(timezone.utc).replace(second=0, microsecond=0)   # the fixtures' now, and the watcher's check
SEEN = AT + timedelta(seconds=20)                        # the page's clock: no age reads 0 s, none sits where
                                                         # 1 min turns into 2
CHECK, NOW = (moment.strftime("%Y-%m-%dT%H:%M:%SZ") for moment in (AT, SEEN))
SHIFT = (14 * 60 + 30 - AT.hour * 60 - AT.minute + 720) % 1440 - 720   # minutes from UTC to where AT is 14:30
ZONE = f"GMT{'-' if SHIFT < 0 else '+'}{abs(SHIFT) // 60:02d}:{abs(SHIFT) % 60:02d}"
TZ = f"PIC{'+' if SHIFT < 0 else '-'}{abs(SHIFT) // 60:02d}:{abs(SHIFT) % 60:02d}"   # the same for the sandbox's
                                                         # Python (POSIX counts hours west): the server's times
THEME = "springnight"                                     # the pictures' theme: a dark one
RELEASED = "2026-09-22T10:00:00Z"                        # the next release's date
STAMP = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ")
major, minor, _ = version[1:].split(".")
NEXT = f"v{major}.{int(minor) + 1}.0"                    # the release the update dialog offers
NOTES = """### Your turn first
- **Changed** One list: Your turn (smallest first), Reviewing now, Author's turn, Quiet. Each card says why it is there and how long ago that happened.

### Automatic review keeps your working hours
- **Added** A PR opened at night gets its review pass when the hours start, smallest first.

### Updates
- **Fixed** `Check for updates` says "You have the latest version" when there is nothing newer.
"""
# the page's clock stays at SEEN: every tick draws the same chip and countdown, and each age is the fixture's own
FROZEN = ("(at => { const Real = Date; window.Date = class extends Real {"
          " constructor(...parts) { super(...(parts.length ? parts : [at])); } static now() { return at; } }; })(%d);")
# the sandbox's folder as ~, as the page writes the home folder elsewhere
TIDY = ("(home => { const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);"
        " for (let node; (node = walk.nextNode());) node.nodeValue = node.nodeValue.split(home).join('~');"
        " document.querySelectorAll('input').forEach(field => { field.value = field.value.split(home).join('~'); });"
        " })(%s)")

box = Sandbox(at=AT)
page = None
try:
    app = os.path.join(box.home, "Applications", "PR Watch.app")
    inside = os.path.join(app, "Contents", "Resources", "pr-watch")
    support = os.path.join(box.home, ".pr-watch")
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *RUNTIME],
                            capture_output=True, text=True, check=True).stdout
    for name in filter(None, listed.split("\0")):        # tracked or new, as they are here
        if os.path.isfile(name):
            os.makedirs(os.path.dirname(os.path.join(inside, name)), exist_ok=True)
            shutil.copy2(name, os.path.join(inside, name))
    for name, text in (("VERSION", version), ("UPSTREAM", "github.com/acme/pr-watch")):
        with open(os.path.join(inside, name), "w") as file:
            file.write(text + "\n")
    env = {"PR_WATCH_CONFIG": "", "FAKE_LAUNCHCTL_NO_RUN": "1", "PR_WATCH_NOW": NOW, "TZ": TZ}   # the app's config and state

    def run(*command, timeout=120):
        done = box.run(list(command), env=env, cwd=inside, timeout=timeout)
        if done.returncode:
            sys.exit(f"{' '.join(command)} failed:\n{done.stdout}{done.stderr}")
        return done.stdout

    def settle():
        """What the run wrote after the fixtures' now (the watcher's log lines and health, the update check, what
        the fake gh keeps of their posts) is dated at the check, AT: the same in every run."""
        for folder in (support, box.fake):
            for root, _, names in os.walk(folder):
                for name in names:
                    path = os.path.join(root, name)
                    try:
                        with open(path) as file:
                            text = file.read()
                    except (OSError, UnicodeDecodeError):
                        continue
                    dated = STAMP.sub(lambda found: min(found.group(), CHECK), text)
                    if dated != text:
                        with open(path, "w") as file:
                            file.write(dated)

    def releases(*tags):                                 # the fake gh's release list of acme/pr-watch
        folder = os.path.join(box.fake, "fixtures", "releases")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "acme__pr-watch.json"), "w") as file:
            json.dump([{"tag_name": tag, "body": notes, "published_at": RELEASED,
                        "draft": False, "prerelease": False,
                        "html_url": f"https://github.com/acme/pr-watch/releases/tag/{tag}",
                        "assets": [{"name": f"PR-Watch-{tag}.dmg{end}", "path": os.path.join(box.home, "none")}
                                   for end in ("", ".sha256")]} for tag, notes in tags], file)
    releases((version, ""))                              # this one: nothing newer yet

    page = browser.Browser(box, width=1240, height=1000, gpu=False)
    page.local(ZONE)

    def size(width, height):
        page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1,
                                                         "mobile": False})
        time.sleep(1.2)                                  # laid out at this size, and one tick drawn

    def shot(name, width, height, ready, theme=THEME, header=True, tall="document.documentElement.scrollHeight",
             clip=None, keep=False):
        """height None: as tall as the page (tall: what measures it), so nothing is cut off. header: the version is in
        it (the setup page and the panel have none). clip: JS for the part [x, y, width, height] on the page, taken
        alone. keep: the picture's bytes returned, not written (a sheet of them)."""
        size(width, height or 1000)
        page.wait(ready)
        looks = ("true" if theme is None else f"document.documentElement.dataset.theme === {json.dumps(theme)}") + (
            f" && document.getElementById('versionBtn').textContent.trim() === {json.dumps(version)}" if header else "")
        try:
            page.wait(looks)
        except AssertionError:
            sys.exit(f"{name}: the page is not in the {theme} theme"
                     + (f" with {version} in its header" if header else ""))
        shown = " (header %s)" % page.js("document.getElementById('versionBtn').textContent.trim()") if header else ""
        page.js("document.fonts.ready.then(() => true)")
        page.wait("!document.querySelector('.toast.show')")
        page.js("document.activeElement.matches('input, textarea, [tabindex=\"-1\"]')"
                " && document.activeElement.blur()")       # no caret, no ring on a sheet's heading
        size(width, height or page.js(tall))
        page.js(TIDY % json.dumps(box.home))
        part = {}
        if clip:
            x, y, w, h = page.js(clip)
            part = {"clip": {"x": x, "y": y, "width": w, "height": h, "scale": 1}, "captureBeyondViewport": True}
        data = base64.b64decode(page.call("Page.captureScreenshot", dict({"format": "png"}, **part), timeout=3 * browser.ANSWER)["data"])
        if keep:
            return data
        with open(os.path.join(out, name + ".png"), "wb") as file:
            file.write(data)
        print(f"wrote {os.path.join(out, name + '.png')}{shown}")

    def part(selector, pad=12, wide=False, below=None):
        """JS for the part of the page an element takes, with pad around it; wide: the page's whole width, from its
        top; below: down to that element's bottom too (an open menu)."""
        return ("((sel, pad, wide, below) => { const r = document.querySelector(sel).getBoundingClientRect(),"
                " b = below ? document.querySelector(below).getBoundingClientRect().bottom : 0,"
                " x = wide ? 0 : Math.max(0, Math.floor(r.left - pad)), y = wide ? 0 : Math.max(0, Math.floor(r.top + scrollY - pad)),"
                " bottom = Math.ceil(Math.max(r.bottom, b) + scrollY + pad);"
                " return [x, y, wide ? document.documentElement.clientWidth : Math.ceil(r.right + pad) - x, bottom - y]; })"
                f"({json.dumps(selector)}, {pad}, {json.dumps(wide)}, {json.dumps(below)})")

    def fresh(address):                                  # loaded again, also where only its #part changes
        page.open("about:blank")
        page.open(address)

    def ctl(*command):                                   # the watcher's controls, as the dashboard's buttons call them
        run(os.path.join(inside, "bin", "pr-watch-ctl.sh"), *command)
        settle()

    if not themes:                                       # a first setup, before anything is installed: step 2
        page.dark(True)
        node = shutil.which("node") or shutil.which("node", path=os.path.expanduser("~/.nvm/versions/node/current/bin"))
        if node:                                         # the ticket board's pane on its fixture (made-up data): the Extras
            board = os.path.join(box.home, "ticketboard-preview.html")   # row's preview, and the sandbox's own copy of it
            with open(board, "w") as file:
                file.write(subprocess.run([node, "plugins/ticketboard/ticketboard/tools/preview.mjs", "80"], cwd=REPO,
                                          capture_output=True, text=True, check=True).stdout)
            page.open(f"file://{board}")
            shot("ticketboard-preview", 700, None, "true", theme=None, header=False, tall="document.body.offsetHeight")
            os.makedirs(os.path.join(inside, "dashboard", "img"), exist_ok=True)
            shutil.copy(os.path.join(out, "ticketboard-preview.png"), os.path.join(inside, "dashboard", "img"))
        else:
            print("no node: ticketboard-preview.png is not taken again")
        proc, base, token = box.start_server(env=env, repo=inside, cards=False)   # no config yet: no check could run
        page.open(f"{base}/setup?t={token}&theme={THEME}")
        page.wait("typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        page.click('#stepper [data-step="1"]')
        page.wait("document.querySelectorAll('[data-pick]').length")
        for repo in ("acme/api", "acme/web"):
            page.click(f'[data-pick="{repo}"]')
        shot("setup-wizard", 1100, 760, "document.querySelectorAll('#step .chosen .pill.green').length === 2"
                                        " && !!document.querySelector('#step .help .ok')", header=False)
        page.click('#stepper [data-step="3"]')           # Extras: the two new rows and the board's preview
        page.wait("!!document.getElementById('oTicketBoard')")
        shot("setup-extras", 1100, None, "!!document.getElementById('oTicketBoard')"
                                         + (" && !!document.querySelector('#boardPreview:not([hidden])')" if node else ""), header=False)
        page.click('[data-how="ticket-workflow"]')       # How it works, over the page
        shot("skill-how-it-works", 1100, 760, "!!document.querySelector('#skhRead h3')", header=False)
        box.stop(proc)

    # installed from the app, the fixture state, one watcher cycle: the chip says OK, Recent has its lines
    with open(box.config) as source:
        config = json.load(source)
    for key in ("state_dir", "tickets_dir", "label", "update_check_interval"):   # the app's defaults
        config.pop(key, None)
    config["title"] = "PR watch"
    shutil.copytree(box.state, support, dirs_exist_ok=True)   # the state folder is the config's (core/home.py)
    with open(os.path.join(support, "config.json"), "w") as file:
        json.dump(config, file, indent=2)
    run(os.path.join(inside, "install.sh"), "--no-wait")
    for full, conclusion, back in (("acme/api", "success", 60), ("acme/web", "failure", 28)):   # main's own CI, for the
        done = (AT - timedelta(minutes=back)).strftime("%Y-%m-%dT%H:%M:%SZ")       # dots: web red since 14:02
        box.repo(full, lambda data, conclusion=conclusion, done=done, full=full: data.setdefault("check_runs", {}).update(main=[{
            "name": "build", "status": "completed", "conclusion": conclusion, "head_sha": data["main_sha"],
            "details_url": f"https://github.com/{full}/actions/runs/1", "started_at": done, "completed_at": done}]))
    run(PY, "bin/pr-watchd.py")
    settle()
    proc, base, token = box.start_server(env=env, repo=inside)
    url = f"{base}/?t={token}"
    cards = "document.querySelectorAll('.card').length && typeof state !== 'undefined' && state && state.update"
    page.open("about:blank", before=FROZEN % (SEEN.timestamp() * 1000))   # for every page from here on
    for theme in themes:
        page.dark(theme == "dark")
        page.open(f"{url}&theme={theme}")
        shot(theme, 1240, 900, cards, theme=theme)
    if not themes:
        fresh(f"{url}&theme={THEME}")
        shot("dashboard-all", 1240, None, cards)
        page.click('[data-tab="api"]')
        shot("dashboard-tab", 1240, 760, "document.querySelector('[data-tab=\"api\"]').classList.contains('on')")
        page.click('[data-tab="all"]')

        # docs/using/<part>/: the header, its check menu open, Repos, Recent, the tour at a card
        on_all = "document.querySelector('[data-tab=\"all\"]').classList.contains('on')"
        shot("header", 1240, None, on_all, clip=part("header", wide=True))
        page.js("openEveryMenu(true); 0")
        shot("header-check-menu", 1240, None, "!document.getElementById('everyMenu').hidden",
             clip=part("header", wide=True, below="#everyMenu"))
        page.js("closeEveryMenu(); checkSteps.toggle(); 0")                    # the status's panel, the check the fixtures ran
        shot("header-check-steps", 1240, None, "!document.getElementById('checkSteps').hidden",
             clip=part("header", wide=True, below="#checkSteps"))
        fresh(f"{url}&theme={THEME}")
        shot("repos", 1240, None, cards, header=False, clip=part("#repoList", pad=0).replace(
            "document.querySelector(sel)", "document.querySelector(sel).parentElement"))
        shot("recent", 1240, None, cards, header=False, clip=part("#timeline", pad=0).replace(
            "document.querySelector(sel)", "document.querySelector(sel).closest('section')"))
        page.wait("typeof tourReady === 'function' && tourReady()")
        page.js("startTour('main'); tourAt = tourSteps.findIndex(s => s.title === 'A PR.'); showTourStep(); 0")   # its stop at a card
        shot("tour", 1240, 900, "document.getElementById('tourTitle').textContent === 'A PR.'")

        # each section of Settings, as tall as it is; Repos & rules with a group and a rule (no fixture PR is theirs)
        config["groups"] = {"design": ["pixel-dana", "pixel-lee"]}
        config["rules"] = [{"group": "design", "review_level": "comments"}]
        with open(os.path.join(support, "config.json"), "w") as file:
            json.dump(config, file, indent=2)
        whole = ("(() => { const sheet = document.querySelector('#settings .sheet'), main = document.getElementById('cfgMain');"
                 " document.activeElement.blur();"
                 " [...document.body.children].forEach(el => { if (el.id !== 'settings') el.style.visibility = 'hidden'; });"
                 " sheet.style.height = '';"
                 " sheet.style.height = (sheet.offsetHeight + main.scrollHeight - main.clientHeight) + 'px';"
                 " return sheet.offsetHeight + 80; })()")      # the sheet grown to hold the whole section, no focus ring,
        # nothing of the page behind it (so they change only with Settings); a new #settings/<id> only changes the hash
        opened = ("document.getElementById('settings').classList.contains('open')"
                  " && document.getElementById('sec_%s').classList.contains('on')"
                  " && !!document.getElementById('teamBox') && !document.getElementById('cfgActions').classList.contains('pinned')"
                  " && !!phoneNow")                      # the phone's state read: no "Looking at the network…"
        for section, name in page.js("SECTIONS.map(([id, name]) => [id, name])"):
            folder = re.sub(r"[^a-z0-9]+", "-", name.lower().replace("&", "and")).strip("-")
            page.open(f"{url}&theme={THEME}#settings/{section}")
            shot(f"settings-{folder}", 1240, None, opened % section, header=False, tall=whole)
        page.open(f"{url}&theme={THEME}#settings/repos")
        page.wait(opened % "repos")
        page.click("#addRule")
        page.js("(() => { const line = document.querySelector('#ruleRows .rr-new .ruleline:last-child'),"
                " set = (q, value) => { const el = line.querySelector(`[data-q=\"${q}\"]`); el.value = value;"
                " el.dispatchEvent(new Event('change', {bubbles: true})); el.dispatchEvent(new Event('input', {bubbles: true})); };"
                " set('repo', 'web'); set('who', 'pixel-lee'); set('review_level', 'none'); return true; })()")
        shot("settings-new-rule", 1240, None, "document.getElementById('cfgActions').classList.contains('pinned')",
             header=False, tall=whole)

        # the next release is out: the update dialog, as its link opens it
        releases((NEXT, NOTES), (version, ""))
        run(PY, "bin/update.py", "check")
        settle()
        page.open("about:blank")
        page.open(f"{url}&theme={THEME}#update")
        shot("dashboard-update", 1240, 1000, "document.getElementById('dialog').classList.contains('open')"
                                             " && document.getElementById('dlgTitle').textContent === 'Update available'")
        # What's new as it opens by itself after an update: the newest release in CHANGELOG.md, since the one before
        with open(os.path.join(inside, "CHANGELOG.md")) as file:
            before = re.findall(r"^## (v\d+\.\d+\.\d+)", file.read(), flags=re.M)[1]
        fresh(f"{url}&theme={THEME}")
        page.wait(cards)
        page.js(f"whatsNewSince({json.dumps(before)}); 0")
        shot("updates-whats-new", 1240, 1000, "document.getElementById('dlgTitle').textContent === \"What's new\""
                                              " && !!document.getElementById('wnOff')")
        # Update asks first while a review runs on what the release changes: the dialog alone
        fresh(f"{url}&theme={THEME}")
        page.wait(cards)
        asked = {"release": "v1.57.0", "from": "v1.56.1", "changes": ["review machinery (bin/, skills/)", "app"],
                 "running": ["api #212 · step 4/6 Find"]}
        page.js(f"updateJobs.choose({json.dumps(asked)}, {{ask, esc, panel: false}}); 0")
        shot("update-jobs", 1240, 1000, "!!document.querySelector('#dlgBody .ujobs')", header=False,
             clip=part("#dialog .box", pad=20))
        releases((version, ""))                          # nothing newer again: the panel shows no Update
        run(PY, "bin/update.py", "check")
        settle()

        # Errors with two records, the Logs sheet at Activity and at Events
        run(PY, "-c", "import sys; sys.path.insert(0, 'bin'); import prwatch;"
            " prwatch.report('watcher', 'warning', 'Can\\'t reach github.com: no network, or the VPN is off',"
            " fix_hint='Check the network or the VPN; this closes by itself once GitHub answers.', repo='web', quiet=True);"
            " prwatch.report('background reviews', 'error', 'api #209: the review session ended before its pass did',"
            " fix_hint='Review now on its card starts another; the session\\'s last lines are in the detail.',"
            " detail='claude exited with status 1', repo='api', quiet=True)")
        settle()
        alone = ("(sheet => { [...document.body.children].forEach(el => { if (el.id !== sheet) el.style.visibility = 'hidden'; });"
                 " return true; })(%s)")            # nothing of the page behind it: it changes only with its sheet
        fresh(f"{url}&theme={THEME}#errors")
        page.wait("document.getElementById('errorsPanel').classList.contains('open')"
                  " && document.querySelectorAll('#errorsPanel .eacts').length >= 2")
        shot("errors", 1240, 900, alone % '"errorsPanel"', header=False)
        fresh(f"{url}&theme={THEME}#logs/activity")
        page.wait("logSheet.shown() && document.querySelectorAll('#actList a.item').length > 0")
        shot("activity", 1240, 900, alone % '"logsPanel"', header=False)
        fresh(f"{url}&theme={THEME}#logs/events")
        shot("logs", 1240, 900, "document.querySelectorAll('#eventsList .item').length > 2 && " + alone % '"logsPanel"',
             header=False)

        # My PRs: a private review of your own api #199, two findings open
        head = "1990000000000000000000000000000000000199"
        link = f"https://github.com/acme/api/blob/{head}/src/retry.py"
        os.makedirs(os.path.join(support, "self-review", "api"), exist_ok=True)
        with open(os.path.join(support, "self-review", "api", "199.json"), "w") as file:
            json.dump({"repo": "api", "pr": 199, "head": head, "reviewedAt": CHECK, "summary": "", "previousHead": "1" * 40,
                       "acs_from": "Acceptance criteria", "acs_numbered": True,
                       "acs": [{"ac": "1", "says": "Retries three times.", "verdict": "met", "file": "src/retry.py", "line": 42,
                                "test": "retriesThreeTimes"},
                               {"ac": "2", "says": "The wait grows each time.", "verdict": "partly", "file": "src/retry.py", "line": 50}],
                       "fixed": [{"id": "f1", "file": "src/client.py", "line": 8, "problem": "No timeout on the call."}],
                       "findings": [
                           {"id": "f2", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.",
                            "fix": "for attempt in range(3):", "since": "earlier", "mark": "", "link": link + "#L42"},
                           {"id": "f3", "file": "src/retry.py", "line": 50, "problem": "The wait does not grow.",
                            "fix": "time.sleep(2 ** attempt)", "since": "new", "mark": "", "link": link + "#L50"}]}, file)
        with open(os.path.join(support, "talk.json"), "w") as file:   # your session and the review, given
            said = {"at": CHECK, "ids": ["f2"], "kind": "reply"}
            json.dump({"api#199": {"given": {"review": 2, "you": 2}, "log": [
                dict(said, **{"from": "you", "to": "review", "who": "API-12", "text": "is three tries enough here?"}),
                dict(said, **{"from": "review", "to": "you", "who": "review", "text": "yes: the client retries too"})]}},
                      file)
        fresh(f"{url}&theme={THEME}#my-prs")
        opens = ("(b => { if (b && b.getAttribute('aria-expanded') !== 'true') b.click();"   # f2's row, opened to its thread
                 " return !!b && b.getAttribute('aria-expanded') === 'true'; })"
                 "(document.querySelector('.minecard .moitem[data-moitem=\"api#199 f2\"] > .morow > .moopen'))")
        shot("my-prs", 1240, None, "document.querySelectorAll('.minecard .finding').length === 2 && " + opens, header=False,
             clip=part("#prs"))

        # background reviews on, three PRs queued (one by Review now, your own in private): the cards' buttons, the queue
        config["auto_review"].update(background=True, quiet_minutes=0)
        with open(os.path.join(support, "config.json"), "w") as file:
            json.dump(config, file, indent=2)
        skill = os.path.join(box.home, ".claude", "skills", "pr-review", "SKILL.md")
        if not os.path.isfile(skill):
            os.makedirs(os.path.dirname(skill), exist_ok=True)
            with open(skill, "w") as file:
                file.write("---\nname: pr-review\n---\nA stub for the pictures.\n")
        os.makedirs(os.path.join(support, "background"), exist_ok=True)
        with open(os.path.join(support, "background", "queue.json"), "w") as file:
            json.dump([{"repo": "api", "pr": 209, "lines": 40, "why": "auto", "at": CHECK, "asked": True},
                       {"repo": "api", "pr": 215, "lines": 2, "why": "auto", "at": CHECK},
                       {"repo": "api", "pr": 199, "lines": 11, "why": "auto", "at": CHECK, "private": True}], file)
        fresh(f"{url}&theme={THEME}")
        queued = cards + " && document.querySelectorAll('#lineList [data-line]').length >= 3"
        shot("cards", 1240, None, queued, header=False, clip=part("#prs"))
        shot("review-queue", 1240, None, queued, header=False, clip=part("#lineBox"))
        # a phone's column is narrow: the Queued band and the others show one line per PR, so no .card may be drawn
        bands = "document.querySelectorAll('#prs .band').length && typeof state !== 'undefined' && state && state.update"
        shot("phone", 390, 844, bands)

        # a gallery state drawn: its frame has content (never a count of the part's states, which grows as states are added)
        def drawn(state, frame):
            return f"!!document.querySelector('.gstate[data-state=\"{state}\"] .{frame} > *')"

        # New ticket's chat with the draft's preview above its box: the gallery's third state, at a phone's width
        fresh(f"{base}/gallery?t={token}&only=newticket&theme={THEME}")
        shot("new-ticket", 1240, None, drawn("the preview", "newticket-frame")
                                       + " && !!document.querySelector('.gstate[data-state=\"the preview\"] .tkpv')", header=False,
             clip=part('.gstate[data-state="the preview"] .newticket-frame', pad=0))

        # A ticket is needed: the gallery's first state, with its three buttons
        fresh(f"{base}/gallery?t={token}&only=ticketneeded&theme={THEME}")
        shot("ticket-needed", 1240, None, drawn("asks", "ticketneeded-frame"),
             header=False, clip=part('.gstate[data-state="asks"] .ticketneeded-frame', pad=0))

        # A ticket's chat with a criterion quoted above its box (Ask ›), from the gallery
        fresh(f"{base}/gallery?t={token}&only=ticketchat&theme={THEME}")
        shot("my-prs-chat", 1240, None, drawn("asked about a row", "ticketchat-frame")
                                        + " && !!document.querySelector('.gstate[data-state=\"asked about a row\"] .cht-quote')", header=False,
             clip=part('.gstate[data-state="asked about a row"] .ticketchat-frame', pad=0))

        # A ticket with one PR as one card and a story with two subtask PRs, from the gallery
        fresh(f"{base}/gallery?t={token}&only=ticketgroups&theme={THEME}")
        shot("my-prs-tickets", 1240, None, drawn("a ticket card and a story card", "ticketgroups-frame"),
             header=False, clip=part('.gstate[data-state="a ticket card and a story card"] .ticketgroups-frame', pad=0))

        # A card's Map: "Where it is" for a PR that waits for GitHub, from the gallery
        fresh(f"{base}/gallery?t={token}&only=statemap&theme={THEME}")
        shot("my-prs-map", 1240, None, drawn("waits for GitHub", "statemap-frame")
                                       + " && document.querySelectorAll('.gstate[data-state=\"waits for GitHub\"] svg g.b').length > 0",
             header=False, clip=part('.gstate[data-state="waits for GitHub"] .statemap-frame', pad=0))

        # A ticket's Map: "Where it is" for a ticket at Building, from the gallery
        fresh(f"{base}/gallery?t={token}&only=mapticket&theme={THEME}")
        shot("my-tickets-map", 1240, None, drawn("a ticket at Building", "statemap-frame")
                                           + " && document.querySelectorAll('.gstate[data-state=\"a ticket at Building\"] svg g.b').length > 0",
             header=False, clip=part('.gstate[data-state="a ticket at Building"] .statemap-frame', pad=0))

        # A teammate's PR you review: "Where it is" for one at Approved, from the gallery
        fresh(f"{base}/gallery?t={token}&only=mapreview&theme={THEME}")
        shot("cards-map", 1240, None, drawn("a reviewed PR at Approved", "statemap-frame")
                                      + " && document.querySelectorAll('.gstate[data-state=\"a reviewed PR at Approved\"] svg g.b').length > 0",
             header=False, clip=part('.gstate[data-state="a reviewed PR at Approved"] .statemap-frame', pad=0))

        # A story's card on My tickets: its subtasks, one expanded, and its comments, from the gallery
        fresh(f"{base}/gallery?t={token}&only=mytickets&theme={THEME}")
        shot("my-tickets", 1240, None, drawn("a story opened, a subtask expanded", "tickets-frame"),
             header=False, clip=part('.gstate[data-state="a story opened, a subtask expanded"] .tickets-frame', pad=0))

        # Questions for others: the gallery's first state, a question that blocks, opened
        fresh(f"{base}/gallery?t={token}&only=questions&theme={THEME}")
        shot("questions-for-others", 1240, None, drawn("blocks, open", "questions-frame")
                                                 + " && !!document.querySelector('.gstate[data-state=\"blocks, open\"] .qrow.open')",
             header=False, clip=part('.gstate[data-state="blocks, open"] .questions-frame', pad=0))

        # the menu-bar panel, at the popover's width, as tall as it is; the app's "closed", so no refresh redraws it
        panel_tall = "document.getElementById('page').offsetHeight"      # the height the page gives the app's panel
        panel_ready = "document.querySelectorAll('#panelBody .ptile').length === 4"

        def panel(pick=None, then=None, keep=True, ready=panel_ready, first=panel_ready):
            fresh(f"{base}/panel?t={token}&theme={THEME}")
            page.wait(first)
            page.js("panelShown(false); 0")
            if pick:
                page.click(f'[data-tile="{pick}"]')
            if then:
                page.js(then + "; 0")
            return shot("menu-bar-panel", 300, None, ready, header=False, tall=panel_tall, keep=keep)

        panel(keep=False)
        # every state of the panel on one sheet, numbered, each with its caption
        states = [("Empty: nothing waits for you", panel(then="state.repos.forEach(r => { r.prs = []; }); state.myPrs = [];"
                                                        " Object.assign(state.background, {queue: {}, running: [], sessions: {}});"
                                                        " renderPanel()")),
                  ("Your turn: the PRs waiting for you", panel("me")),
                  ("Reviewing: the pass running now", panel("reviewing")),
                  ("Queued: what reviews next, in order", panel("queued")),
                  ("My PRs: yours and their private review", panel("mine")),
                  ("Errors, inside the panel", panel(then="panelErrors(true); setTimeout(() => document.activeElement.blur(), 300)",
                                                     ready="document.querySelectorAll('#panelErrList .perr1').length > 0")),
                  ("Power: the question first, as menu rows", panel(then="document.getElementById('powerBtn').click()",
                                                      ready="document.getElementById('dialog').classList.contains('open')"))]
        every = config.get("check_interval", 60)
        config["check_interval"] = 0                    # Manual: the picker's "manual", only Check now checks
        with open(os.path.join(support, "config.json"), "w") as file:
            json.dump(config, file, indent=2)
        states.append(("Manual: only Check now checks", panel()))
        config["check_interval"] = every
        with open(os.path.join(support, "config.json"), "w") as file:
            json.dump(config, file, indent=2)
        ctl("shutdown")
        off = "document.body.classList.contains('poff')"
        states.append(("Shut down: nothing runs until Power on", panel(ready=off, first=off)))
        ctl("power-on")
        for flag in (".pr-watchd.check-now",):           # Power on asks for a check the fake launchctl never runs
            if os.path.exists(os.path.join(support, flag)):
                os.remove(os.path.join(support, flag))
        sheet = os.path.join(box.home, "panel-states.html")
        with open(sheet, "w") as file:
            file.write("<!doctype html><meta charset=utf-8><style>body { margin: 0; padding: 28px; background: #16181b;"
                       " font: 13px -apple-system, system-ui, sans-serif; color: #d6d9de; width: 1044px; }"
                       " .grid { display: grid; grid-template-columns: repeat(3, 300px); gap: 32px 40px; align-items: start; }"
                       " figure { margin: 0; } figcaption { margin: 0 0 8px; font-weight: 600; }"
                       " img { display: block; width: 300px; border-radius: 10px; box-shadow: 0 6px 24px #0008; }"
                       "</style><div class=grid>" + "".join(
                           f"<figure><figcaption>{n} · {caption}</figcaption>"
                           f"<img src=\"data:image/png;base64,{base64.b64encode(data).decode()}\"></figure>"
                           for n, (caption, data) in enumerate(states, 1)) + "</div>")
        page.open(f"file://{sheet}")
        shot("menu-bar-panel-states", 1100, None, "[...document.images].every(i => i.complete)", theme=None,
             header=False, tall="document.body.offsetHeight")

    if page.errors():
        sys.exit(f"the page had errors: {page.errors()}")
finally:
    if page:
        page.close()
    box.close()
PY
