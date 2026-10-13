"""What the updates tests share: the top as a test gives it (Top, the feature's top.py), and a release of GitHub's
list."""
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))

JOB = {"pr": "api #212", "kind": "review", "step": "step 4/6 Find", "stop": ["api", 212], "kept": True}
BY_HAND = {"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False}


class Top:
    """The top's parts as a test gives them (top.py's Top): the jobs that run (`jobs`), shut down (`off`), after
    hours, the next look in seconds, the release What's new last showed as the page kept it (`seen`). Each part keeps
    what it was asked in `asked`: (part, its arguments but the config). stop_jobs stops each job with a stop (gone
    from `jobs`) and gives the others."""

    def __init__(self, jobs=(), off=None, after_hours=False, next_look=300.0, seen=None):
        self.jobs, self.shut, self.night, self.look, self.seen = list(jobs), off, after_hours, next_look, seen
        self.asked = []

    def ask(self, part, *args):
        self.asked.append((part, *args))

    def parts(self, name):
        """The arguments of each time `name` was asked, in order."""
        return [found[1:] for found in self.asked if found[0] == name]

    def off(self, config):
        self.ask("off")
        return self.shut

    def after_hours(self, config):
        self.ask("after_hours")
        return self.night

    def next_look(self, config):
        self.ask("next_look")
        return self.look

    def running_jobs(self, config):
        self.ask("running_jobs")
        return list(self.jobs)

    def stop_jobs(self, config, jobs):
        self.ask("stop_jobs", jobs)
        self.jobs = [job for job in self.jobs if not job["stop"]]
        return [job for job in jobs if not job["stop"]]

    def keep_for_jobs(self, config, version):
        self.ask("keep_for_jobs", version)
        return os.path.join(config["state_dir"], "app-old", version)

    def job_ended(self, config):
        self.ask("job_ended")
        return False

    def network_failure(self, failure, host, place, detail=None, state_dir=None):
        self.ask("network_failure", host, place)
        return "can't reach" in str(failure)

    def network_recovered(self, host, state_dir=None):
        self.ask("network_recovered", host)

    def steps_may_work(self, state_dir):
        self.ask("steps_may_work")

    def after_update(self, state_dir, result, running):
        self.ask("after_update", result.get("updated"))
        return result

    def notify(self, config, text, group=None, subtitle=None):
        self.ask("notify", text, subtitle)
        return "kit"

    def whats_new_seen(self, state_dir):
        self.ask("whats_new_seen", state_dir)
        return self.seen


def release(tag, prerelease=False, draft=False):
    """One entry of GitHub's release list, with its DMG and the DMG's .sha256 attached."""
    dmg = f"PR-Watch-{tag}.dmg"
    return {"tag_name": tag, "prerelease": prerelease, "draft": draft, "body": f"### A change in {tag}\n- **Added** It.\n",
            "published_at": "2030-01-02T10:00:00Z", "html_url": f"https://github.com/acme/pr-watch/releases/tag/{tag}",
            "assets": [{"name": name, "browser_download_url": f"file:///releases/{name}"} for name in (dmg, dmg + ".sha256")]}


LISTED = [release("v1.3.0", draft=True), release("v1.2.0", prerelease=True), release("v1.1.0"), release("v1.0.0")]
