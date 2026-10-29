"""The host: what every feature plugs into (ARCHITECTURE.md, "The host and its hook points"). It stays small: the
hook points, each a written contract (POINTS), and core's services a feature may use. A feature may offer points of
its own (its api.py's POINTS, named after it) and name the features it needs (NEEDS): plug() takes them in need
order. A feature's register(host) hooks what it needs and never imports the watcher, the dashboard or another
feature's insides; turning a feature off is not registering it. A feature's tests plug it into the test kit instead
(tests/kit.py: this host with fakes)."""
from typing import Any

POINTS = {                                             # each hook point: when it runs, what a hook gets and gives back
    "check.start": "a check of the watcher about to start, before it writes a line: hook(config, state_dir, at); "
                   "gives nothing",
    "check": "after each check of the watcher, its steps done: hook(config, state_dir, at); gives nothing",
    "pr.changed": "a PR the watcher read changed since its last check: hook(config, repo, pr, before); gives nothing",
    "card.parts": "what a PR's card shows: hook(config, repo, pr) -> a list of parts, [] for none",
    "routes": "the dashboard's addresses: hook() -> {(method, path): handler(request, state_dir) -> (status, answer)}",
    "settings": "a feature's block of config.json: hook() -> {key: its defaults}; the config is filled in with them",
    "save.compare": "a feature's keys of config.json as its parts read them, for the keys a Save changes "
                    "(bin/settings/save.py): hook(config) -> that config with them so; each hook gets the answer of "
                    "the one before",
    "save.done": "config.json saved with changes (bin/settings/save.py): hook(config, changed), the config as it "
                 "reads after the save, changed [(key, old value, new value)] as settings.log names them; gives "
                 "nothing",
    "errors": "a failure reported, or one working again: hook(\"report\" | \"recovered\", *args, **fields), with "
              "prwatch.report's or prwatch.recovered's arguments -> the record written, or None",
    "report.filed": "a session filed `pr-watch-ctl.sh report` (bin/errors/ctl.py): hook(config, record, text, "
                    "background), record as errors.log keeps it, text the words reported, background the "
                    "PR_WATCH_BACKGROUND (tmux name) of the window it ran in, \"\" for none; gives nothing",
    "pass.start": "a pass of PR Watch's own about to start (reviews, private reviews, short passes, Auto-fix, ticket "
                  "sessions, answering your session): hook(config, kind, now) -> None, or {\"limit\", \"until\"} when "
                  "a limit holds it",
    "errors.held": "a failure about to be reported, before the errors point: hook(*args, **fields), with "
                   "prwatch.report's arguments -> True keeps it out (a failure the network pause stands for)",
}


class Host:
    """The hook points, and core's services: clock() -> now (a datetime); config() -> the settings (a dict);
    notify(config, text, url=None, group=None, subtitle=None, critical=False, at=None, state_dir=None, card=None) ->
    one notification by the rule every part keeps (none while shut down; only a critical one with the Notifications
    switch off or outside the working hours at `at`; a click opens `card`, core/pagelink.py, else `url`); github: gh,
    gh_text and once (core/github.py); log(state_dir, line, name="actions.log") -> one line in actions.log, or in the
    log `name` of the state folder (core/log.py); jira: login and call (core/jira.py), None where nothing reads
    Jira; plan: plan() -> planread.read's answer, None where the real read is used (core/planread.py)."""

    def __init__(self, clock, config, notify, github, log, jira=None, plan=None):
        self.clock, self.config, self.notify, self.github, self.log = clock, config, notify, github, log
        self.jira: Any = jira
        self.plan: Any = plan
        self.points = dict(POINTS)
        self.hooks = {point: [] for point in self.points}
        self.plugged = set()

    def hooked(self, point):
        if point not in self.points:
            raise KeyError(f"no hook point {point!r}: the points are {', '.join(self.points)}")
        return self.hooks[point]

    @staticmethod
    def name_of(feature):
        """A feature's name: its module's first part (rebase.api -> rebase, heldmine -> heldmine)."""
        return feature.__name__.split(".")[0]

    def offer(self, feature):
        """Takes the points a feature offers (its POINTS, each named <feature>.<x>) and counts it plugged; returns the
        host. A point taken twice or named after another feature is a ValueError."""
        name = self.name_of(feature)
        for point in getattr(feature, "POINTS", {}):
            if not point.startswith(f"{name}.") or point in self.points:
                raise ValueError(f"{name} may not offer {point!r}: a point is named {name}.<x> and offered once")
            self.points[point], self.hooks[point] = feature.POINTS[point], []
        self.plugged.add(name)
        return self

    def plug(self, *features):
        """Plugs each feature in need order: it offers its points, then registers (if it has register). One whose NEEDS
        are not all plugged waits for them; the ones still waiting at the end are skipped. Returns the host."""
        waiting = [f for n, f in {self.name_of(f): f for f in features}.items() if n not in self.plugged]
        while waiting:
            ready = [f for f in waiting if set(getattr(f, "NEEDS", ())) <= self.plugged]
            if not ready:
                return self
            for feature in ready:
                self.offer(feature)
                if hasattr(feature, "register"):
                    feature.register(self)
            waiting = [f for f in waiting if f not in ready]
        return self

    def on(self, point, hook):
        """Hooks `hook` to `point` (one of POINTS); a point's hooks run in the order they were hooked."""
        self.hooked(point).append(hook)

    def fire(self, point, *args, **fields):
        """Runs every hook of `point` with these arguments; gives back what each one gave, in order."""
        return [hook(*args, **fields) for hook in self.hooked(point)]

    def merged(self, point):
        """The tables a point's hooks give, as one: two features may not give the same key."""
        table = {}
        for found in self.fire(point):
            taken = table.keys() & found.keys()
            if taken:
                raise ValueError(f"two features give {sorted(taken)} to {point}")
            table.update(found)
        return table

    def routes(self):
        """Every feature's dashboard addresses: {(method, path): handler(request, state_dir) -> (status, answer)}."""
        return self.merged("routes")

    def settings(self):
        """Every feature's block of config.json with its defaults: {key: defaults}."""
        return self.merged("settings")

    def held(self, config, kind, now):
        """The first answer of the pass.start hooks: {"limit", "until"} when a limit holds a pass of this `kind`, else
        None."""
        return next((found for found in self.fire("pass.start", config, kind, now) if found), None)

    def report(self, *args, **fields):
        """A failure, to the errors point (prwatch.report's arguments): the record written, or None when nothing
        took it (the errors feature not registered) or a hook of errors.held kept it out."""
        if any(self.fire("errors.held", *args, **fields)):
            return None
        return next((record for record in self.fire("errors", "report", *args, **fields) if record is not None), None)

    def recovered(self, *args, **fields):
        """A failure that works again, to the errors point (prwatch.recovered's arguments)."""
        self.fire("errors", "recovered", *args, **fields)
