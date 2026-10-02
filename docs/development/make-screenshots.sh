#!/bin/bash
# Takes the README's pictures of the dashboard, its menu-bar panel and the setup page, in the Spring Night theme
# (a dark one), from the test fixtures (tests/fixtures/default: acme/api and acme/web, reviewed by octo-reviewer).
# bin/release.sh runs it before each release commit, with the version it releases, and make-theme-preview.sh, which
# cuts docs/using/themes.png from the shots this takes with --themes.
#   docs/development/make-screenshots.sh [--version vX.Y.Z] [out-dir]
#                             default: each picture into the folder of the doc that shows it (docs/<doc>/ or
#                             docs/<doc>/<part>/, where it is already; a new settings-<section>.png in
#                             docs/configuration/<section>/, another new one in docs/using/), and the newest release
#                             tag here
#     dashboard-all.png       1240 wide, as tall as the page (about 1080): All, with Your turn, Reviewing now
#                                        (its step and what it waits for), Author's turn, Quiet, Repos and Recent
#     dashboard-tab.png       1240x760   one repo's tab (api)
#     settings-<section>.png  1240 wide, as tall as the section: each section of ⚙ Settings (SECTIONS on the page,
#                                        opened with #settings/<id>; <section> is its name: repos-and-rules), with a
#                                        group and a rule in Repos & rules, into docs/configuration/<section>/;
#                                        nothing of the page behind the sheet, so they change only with Settings
#     settings-new-rule.png   1240 wide: Repos & rules with a rule being made, before Save
#     dashboard-update.png    1240x1000  the update dialog: the next release (a fixture), what changed, Update now
#     setup-wizard.png        1100x760   a first setup's step 2, You & repos, with acme/api and acme/web ticked
#     menubar-panel.png       300 wide, as tall as the panel: the desktop app's menu-bar panel (/panel), its tiles
#                                        and the Your turn rows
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
  work=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-pictures.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  CHROME=$chrome docs/development/make-screenshots.sh --version "$VERSION" "$work"
  for png in "$work"/*.png; do
    name=${png##*/}; section=${name#settings-}; section=docs/configuration/${section%.png}
    home=$(ls docs/*/"$name" docs/*/*/"$name" 2>/dev/null | head -1 || true)   # bin/release.sh puts them by the same rule
    [ -n "$home" ] || { [[ $name == settings-* ]] && [ -d "$section" ] && home=$section/$name; } || true
    home=${home:-docs/using/$name}
    cp "$png" "$home"; echo "put $home"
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
    support = os.path.join(box.home, "Library", "Application Support", "PR Watch")
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *RUNTIME],
                            capture_output=True, text=True, check=True).stdout
    for name in filter(None, listed.split("\0")):        # tracked or new, as they are here
        if os.path.isfile(name):
            os.makedirs(os.path.dirname(os.path.join(inside, name)), exist_ok=True)
            shutil.copy2(name, os.path.join(inside, name))
    for name, text in (("VERSION", version), ("UPSTREAM", "github.com/acme/pr-watch")):
        with open(os.path.join(inside, name), "w") as file:
            file.write(text + "\n")
    env = {"PR_WATCH_CONFIG": "", "FAKE_LAUNCHCTL_NO_RUN": "1", "PR_WATCH_NOW": NOW}   # the app's config and state

    def run(*command, timeout=120):
        done = box.run(list(command), env=env, cwd=inside, timeout=timeout)
        if done.returncode:
            sys.exit(f"{' '.join(command)} failed:\n{done.stdout}{done.stderr}")
        return done.stdout

    def settle():
        """What the run wrote after the fixtures' now (the watcher's log lines and health, the update check, what
        the fake gh keeps of their posts) is dated at the check, AT: the same in every run."""
        for folder in (os.path.join(support, "state"), box.fake):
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

    def shot(name, width, height, ready, theme=THEME, header=True, tall="document.documentElement.scrollHeight"):
        """height None: as tall as the page (tall: what measures it), so nothing is cut off. header: the version is in
        it (the setup page and the panel have none)."""
        size(width, height or 1000)
        page.wait(ready)
        looks = f"document.documentElement.dataset.theme === {json.dumps(theme)}" + (
            f" && document.getElementById('versionBtn').textContent.trim() === {json.dumps(version)}" if header else "")
        try:
            page.wait(looks, timeout=10)
        except AssertionError:
            sys.exit(f"{name}: the page is not in the {theme} theme"
                     + (f" with {version} in its header" if header else ""))
        shown = " (header %s)" % page.js("document.getElementById('versionBtn').textContent.trim()") if header else ""
        page.js("document.fonts.ready.then(() => true)")
        page.wait("!document.querySelector('.toast.show')")
        page.js("document.activeElement.matches('input, textarea') && document.activeElement.blur()")   # no caret
        size(width, height or page.js(tall))
        page.js(TIDY % json.dumps(box.home))
        with open(os.path.join(out, name + ".png"), "wb") as file:
            file.write(base64.b64decode(page.call("Page.captureScreenshot", {"format": "png"}, timeout=60)["data"]))
        print(f"wrote {os.path.join(out, name + '.png')}{shown}")

    if not themes:                                       # a first setup, before anything is installed: step 2
        page.dark(True)
        proc, base, token = box.start_server(env=env, repo=inside)
        page.open(f"{base}/setup?t={token}&theme={THEME}")
        page.wait("typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        page.click('#stepper [data-step="1"]')
        page.wait("document.querySelectorAll('[data-pick]').length")
        for repo in ("acme/api", "acme/web"):
            page.click(f'[data-pick="{repo}"]')
        shot("setup-wizard", 1100, 760, "document.querySelectorAll('#step .chosen .pill.green').length === 2"
                                        " && !!document.querySelector('#step .help .ok')", header=False)
        box.stop(proc)

    # installed from the app, the fixture state, one watcher cycle: the chip says OK, Recent has its lines
    with open(box.config) as source:
        config = json.load(source)
    for key in ("state_dir", "tickets_dir", "label", "update_check_interval"):   # the app's defaults
        config.pop(key, None)
    config["title"] = "PR watch"
    os.makedirs(support, exist_ok=True)
    with open(os.path.join(support, "config.json"), "w") as file:
        json.dump(config, file, indent=2)
    shutil.copytree(box.state, os.path.join(support, "state"), dirs_exist_ok=True)
    run(os.path.join(inside, "install.sh"), "--no-wait")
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
        page.open(f"{url}&theme={THEME}")
        shot("dashboard-all", 1240, None, cards)
        page.click('[data-tab="api"]')
        shot("dashboard-tab", 1240, 760, "document.querySelector('[data-tab=\"api\"]').classList.contains('on')")
        page.click('[data-tab="all"]')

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
        page.js("(() => { const line = document.querySelector('#ruleRows .ruleline:last-child'),"
                " set = (q, value) => { const el = line.querySelector(`[data-q=\"${q}\"]`); el.value = value;"
                " el.dispatchEvent(new Event('change', {bubbles: true})); el.dispatchEvent(new Event('input', {bubbles: true})); };"
                " set('repo', 'web'); set('who', 'pixel-lee'); set('review_level', 'none'); return true; })()")
        shot("settings-new-rule", 1240, None, "document.getElementById('cfgActions').classList.contains('pinned')",
             header=False, tall=whole)

        # the menu-bar panel, at the popover's width, as tall as it is; the app's "closed", so no refresh redraws it
        page.open(f"{base}/panel?t={token}&theme={THEME}")
        page.wait("document.querySelectorAll('#panelBody .pr').length > 0")
        page.js("panelShown(false); 0")
        shot("menubar-panel", 300, None, "document.querySelectorAll('#panelBody .ptile').length === 4", header=False,
             tall="document.getElementById('page').offsetHeight")        # the height the page gives the app's panel

        # the next release is out: the update dialog, as its link opens it
        releases((NEXT, NOTES), (version, ""))
        run(PY, "bin/update.py", "check")
        settle()
        page.open("about:blank")
        page.open(f"{url}&theme={THEME}#update")
        shot("dashboard-update", 1240, 1000, "document.getElementById('dialog').classList.contains('open')"
                                             " && document.getElementById('dlgTitle').textContent === 'Update available'")
    if page.errors():
        sys.exit(f"the page had errors: {page.errors()}")
finally:
    if page:
        page.close()
    box.close()
PY
