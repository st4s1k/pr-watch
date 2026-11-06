"""The parity run's git: a scenario's `git` ({"repo": "acme/api", "main": {path: text}, "branches": {"<PR number>":
{"branch": name, "files": {path: text}}}, "then_main": {path: text}}) makes, in each app's sandbox, a local bare
remote with main, a branch for each PR (its head, set in the fixture), and a later commit on main that leaves them
behind or in conflict. The repo's `folder` in the config is its clone. After an app has acted, `Remote.refs()` lists the
remote's refs the way both apps can be compared: a commit's sha holds the clock, so a ref says its tree, its commits
since main, whether main lies under it and whether it moved from the head the PR had.
Python on purpose, as parity_run.py: it uses the old kit's Sandbox and goes with it.
"""
import os


class Remote:
    def __init__(self, box, spec):
        self.box, self.full = box, spec["repo"]
        self.heads = {}                                 # branch -> the head the PR had when the run began
        self.clone = box.reference_repo(self.full, spec["main"])
        self.remote = os.path.join(box.home, "remotes", self.full + ".git")
        work = os.path.join(box.home, "pushers", self.full)
        for number, one in spec["branches"].items():
            self.heads[one["branch"]] = self.commit(work, one["branch"], one["files"])
            box.repo(self.full, lambda data, number=int(number), one=one: self.point(data, number, one["branch"]))
        if spec.get("then_main"):
            box.push_to(self.full, spec["then_main"], "main moves on")
        box.edit_config(lambda config: config["repos"][0].update(folder=self.clone))

    def commit(self, work, branch, files):
        """A commit of `files` on `branch` (from main), pushed; its sha."""
        box = self.box
        box.git(work, "checkout", "-q", "-b", branch)
        for path, text in files.items():
            os.makedirs(os.path.dirname(os.path.join(work, path)), exist_ok=True)
            with open(os.path.join(work, path), "w") as out:
                out.write(text)
        box.git(work, "add", "-A")
        box.git(work, "commit", "-q", "-m", f"change on {branch}")
        box.git(work, "push", "-q", self.remote, branch)
        sha = box.git(work, "rev-parse", "HEAD")
        box.git(work, "checkout", "-q", "main")
        return sha

    def point(self, data, number, branch):
        for pr in data["prs"]:
            if pr["number"] == number:
                pr.update(headRefName=branch, headRefOid=self.heads[branch], baseRefName="main")

    def refs(self):
        """Every ref of the remote: {ref: {tree, commits, onMain, moved}}, `commits` the subjects since main."""
        box, found = self.box, {}
        for ref in box.git(self.remote, "for-each-ref", "--format=%(refname)").splitlines():
            name = ref.replace("refs/heads/", "")
            since = "" if name == "main" else box.git(self.remote, "log", "--format=%s", f"main..{ref}")
            found[ref] = {"tree": box.git(self.remote, "rev-parse", f"{ref}^{{tree}}"),
                          "commits": since.splitlines(),
                          "onMain": box.run(["git", "-C", self.remote, "merge-base", "--is-ancestor", "main", ref]).returncode == 0,
                          "moved": name in self.heads and box.git(self.remote, "rev-parse", ref) != self.heads[name]}
        return found
