"""After an update, what install.sh would change, applied again by the new code (bin/update.py reapply and
reapply-app): the LaunchAgent (only if its plist changed, or a pause from before is Manual now), the Desktop app of a
checkout (rebuilt when it changed), config.json's switches (older ones moved to {"on": …}), the installed skills
merged with the new release (bin/skillsync.py), and what an older version wrote in the repos (bin/setup.py). The app
shell's part of an update: it stays with the top (launchd,
the setup) while the update itself is bin/updates/.

    DRY_RUN=1            changes nothing: it says what it would do
    PR_WATCH_APPLY_DRY=1 only reports the app / LaunchAgent / skills steps (used by the tests, so a test never
                         touches the real LaunchAgent)"""
import os
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402
import skillsync  # noqa: E402
from updates import api as updates  # noqa: E402


def reapply(config, before, after, commits=None, sources=()):
    """What install.sh would change after an update: the LaunchAgent, the Desktop app of a checkout (`commits`:
    (old, new); none for the desktop app, which was swapped whole), the installed skills (`before` and `after`:
    their names; `sources`: the app it replaced, see skillsync.update) and what an older version wrote in the repos
    (setup.clean_repos). Returns a list of short steps."""
    dry = os.environ.get("PR_WATCH_APPLY_DRY") == "1" or os.environ.get("DRY_RUN") == "1"
    home = os.path.expanduser("~")
    steps = []

    # LaunchAgent: re-render; reload only when the plist it would write differs from the one in use. One that runs
    # another copy stays there: only Install and Run it from here move it.
    plist = os.path.join(home, "Library", "LaunchAgents", config["label"] + ".plist")
    away = prwatch.watcher_elsewhere(config)
    if not os.path.exists(plist):
        steps.append("watcher not installed here, skipped")
    elif away:
        steps.append(prwatch.left_there(away))
    else:
        # Pause is gone: one an older version left is Manual from here on (check_interval 0, so the plist changes).
        # A pause until Resume of a much older version took the watcher out of launchd (and disabled it), so no
        # update came while it stood: it is loaded again.
        moved = os.path.exists(os.path.join(config["state_dir"], prwatch.PAUSE_FILE)) and not dry
        moved = moved and prwatch.pause_to_manual(config) is not None
        if moved:
            config = dict(config, check_interval=0)
        rendered = prwatch.render_plist(config)
        with open(plist) as current:
            same = current.read() == rendered
        unloaded = moved and not prwatch.agent_loaded(config["label"])
        if same and not unloaded:
            steps.append("watcher unchanged")
        elif dry:
            steps.append(f"would rewrite {os.path.basename(plist)} and reload the watcher")
        elif prwatch.off_state(config):                  # shut down: the new plist waits for Power on
            with open(plist + ".tmp", "w") as out:
                out.write(rendered)
            os.replace(plist + ".tmp", plist)
            steps.append("watcher plist rewritten; it stays off until you power it on")
        else:
            domain = f"gui/{os.getuid()}"
            prwatch.launchctl("bootout", f"{domain}/{config['label']}")
            with open(plist + ".tmp", "w") as out:
                out.write(rendered)
            os.replace(plist + ".tmp", plist)
            if unloaded:
                prwatch.launchctl("enable", f"{domain}/{config['label']}")
            loaded = prwatch.launchctl("bootstrap", domain, plist)
            if loaded.returncode == 0:
                steps.append("watcher reloaded")
            else:                                        # nothing checks, reviews or updates until it loads
                problem = "launchctl bootstrap failed: " + (prwatch.one_line(loaded.stderr or loaded.stdout, 160)
                                                            or f"exit status {loaded.returncode}")
                steps.append(updates.RELOAD_FAILED + problem)
                prwatch.report("background job", "critical", f"The watcher is not loaded: {problem}",
                               detail=f"After the update: {loaded.stderr or loaded.stdout}",
                               state_dir=config["state_dir"],
                               fix_hint="Press Power on. If it fails again: ⚙ Settings → Re-run setup → Install.")

    # Desktop app of a checkout: rebuilt where one is installed (install.sh --no-app leaves none) when its code
    # changed, or when it is still the older AppleScript app.
    app = os.path.join(home, "Desktop", config["title"] + ".app")
    if commits and not os.path.isdir(app):
        steps.append("Desktop app not installed here, skipped")
    elif commits and os.path.exists(os.path.join(app, "Contents", "MacOS", "PR Watch")) \
            and not updates.differs(*commits, "app", "bin/build-app.sh"):
        steps.append("Desktop app unchanged")
    elif commits and dry:
        steps.append(f"would rebuild {os.path.basename(app)}")
    elif commits:
        built = subprocess.run([os.path.join(prwatch.REPO_DIR, "bin", "build-app.sh"), "--link", app],
                               capture_output=True, text=True, timeout=600)
        steps.append("Desktop app rebuilt" if built.returncode == 0 else
                     "Desktop app rebuild FAILED: " + prwatch.one_line(built.stderr or built.stdout, 120))

    # config.json: every switch kept as {"on": …} (an older one moved once; settings.log says so).
    try:
        moved = prwatch.settings_api.move_switches(prwatch.HOST, dry)
        steps += [moved] if moved else []
    except Exception as failure:                          # an update never fails on it: the next one tries again
        steps.append(f"switches not moved: {prwatch.one_line(str(failure), 120)}")

    # Skills: the installed copies merged with the new release; ones still linked into a copy of pr-watch (an
    # older install's) copied out first, with the edits made through the link (`sources`: the app it replaced).
    if dry:
        steps.append("would sync the installed skills")
    else:
        try:
            steps += skillsync.update(config, sources, added=after - before)
        except (OSError, subprocess.SubprocessError) as failure:     # the next update or Install tries again
            steps.append(f"skills not synced: {prwatch.one_line(str(failure), 120)}")
            prwatch.report("updates", "error", "The update could not sync the installed skills",
                           detail=str(failure), state_dir=config["state_dir"],
                           fix_hint="⚙ Settings → Re-run setup → Install syncs them again.")

    # Nothing in the repos: what an older version wrote in their folders goes (its hook in .claude/, the backups);
    # the PR list for sessions you open is one hook in ~/.claude/settings.json, kept pointing at this copy.
    try:
        import setup                                      # here, in the try: an update never fails on it
        steps += setup.clean_repos(config, dry=dry, by="update: the old hook adopted")
        if config.get("session_list"):                    # the one hook, pointing at this copy
            status = setup.merge_hook(dry=dry, config=config)[0]
            if status != "present":
                steps.append(f"session hook: {status}")
    except Exception as failure:                          # an update never fails on it: the next one tries again
        steps.append(f"repo folders not cleaned: {prwatch.one_line(str(failure), 120)}")
    return steps
