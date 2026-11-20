//! Real git for the tests of what prw does to a PR: a temp bare remote with `main` and the PR's branch (one commit over
//! main), a teammate's clone of it, and the sandbox's HOME pointed at it (`url.insteadOf`), so the clone prw makes
//! from `https://github.com/acme/orders.git` lands on the temp remote.
#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use testkit::Sandbox;

pub const BRANCH: &str = "feature/x-167";
pub const TITLE: &str = "ORD-5 Add the thing";
/// A second PR, built on the first one's branch.
pub const STACK: &str = "feature/y-168";
pub const STACK_TITLE: &str = "ORD-6 Add the other thing";

/// `git <args>` in `dir` with the sandbox's HOME (its identity and url rules); its answer, trimmed.
pub fn git(s: &Sandbox, dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("HOME", s.home())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The temp remote, a teammate's clone of it and the PR branch's head as it was first pushed.
pub struct Remote {
    pub dir: PathBuf,
    pub teammate: PathBuf,
    pub head: String,
}

impl Remote {
    /// The remote branch's head now.
    pub fn branch_head(&self, s: &Sandbox) -> String {
        git(
            s,
            &self.dir,
            &["rev-parse", &format!("refs/heads/{BRANCH}")],
        )
    }

    /// How many commits the branch has over main, and the subject of its head.
    pub fn over_main(&self, s: &Sandbox) -> (usize, String) {
        let range = format!("main..refs/heads/{BRANCH}");
        let count = git(s, &self.dir, &["rev-list", "--count", &range]);
        let subject = git(
            s,
            &self.dir,
            &["log", "-1", "--format=%s", &format!("refs/heads/{BRANCH}")],
        );
        (count.parse().unwrap(), subject)
    }

    /// A file of the branch's head.
    pub fn file(&self, s: &Sandbox, name: &str) -> String {
        git(
            s,
            &self.dir,
            &["show", &format!("refs/heads/{BRANCH}:{name}")],
        )
    }

    /// The head of a branch of the remote.
    pub fn head_of(&self, s: &Sandbox, branch: &str) -> String {
        git(
            s,
            &self.dir,
            &["rev-parse", &format!("refs/heads/{branch}")],
        )
    }

    /// How many commits `branch` has over `base`.
    pub fn commits_over(&self, s: &Sandbox, base: &str, branch: &str) -> usize {
        let range = format!("refs/heads/{base}..refs/heads/{branch}");
        git(s, &self.dir, &["rev-list", "--count", &range])
            .parse()
            .unwrap()
    }

    /// A file of a branch's head.
    pub fn file_of(&self, s: &Sandbox, branch: &str, name: &str) -> String {
        git(
            s,
            &self.dir,
            &["show", &format!("refs/heads/{branch}:{name}")],
        )
    }

    /// A teammate pushes a commit to main (`name` written with `text`); main's new head.
    pub fn main_moves(&self, s: &Sandbox, name: &str, text: &str) -> String {
        git(s, &self.teammate, &["checkout", "-q", "main"]);
        std::fs::write(self.teammate.join(name), text).unwrap();
        git(s, &self.teammate, &["add", name]);
        git(s, &self.teammate, &["commit", "-q", "-m", "main moves"]);
        git(s, &self.teammate, &["push", "-q", "origin", "main"]);
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        self.head_of(s, "main")
    }

    /// A second PR is built on the first one's branch (one commit adding d.txt); its head.
    pub fn stacked(&self, s: &Sandbox) -> String {
        git(s, &self.teammate, &["checkout", "-q", "-b", STACK, BRANCH]);
        std::fs::write(self.teammate.join("d.txt"), "the other thing\n").unwrap();
        git(s, &self.teammate, &["add", "d.txt"]);
        git(s, &self.teammate, &["commit", "-q", "-m", STACK_TITLE]);
        git(s, &self.teammate, &["push", "-q", "origin", STACK]);
        let head = git(s, &self.teammate, &["rev-parse", "HEAD"]);
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        head
    }

    /// The PR's branch was built on `feature/w-166` (two commits writing b.txt "draft", then "the base"): that branch
    /// squash-merged into main as one commit and was deleted, and the PR's branch now has one commit of its own on top
    /// of it (b.txt "the thing"), force-pushed. A plain rebase onto main clashes on "draft"; only the own commit applies.
    /// The parent's last head and the PR's new head.
    pub fn squashed_under(&self, s: &Sandbox) -> (String, String) {
        let t = &self.teammate;
        let write = |text: &str, message: &str| {
            std::fs::write(t.join("b.txt"), text).unwrap();
            git(s, t, &["add", "b.txt"]);
            git(s, t, &["commit", "-q", "-m", message]);
        };
        git(s, t, &["checkout", "-q", "-B", "feature/w-166", "main"]);
        write("draft\n", "draft");
        write("the base\n", "the base");
        git(s, t, &["push", "-q", "origin", "feature/w-166"]);
        let parent = git(s, t, &["rev-parse", "HEAD"]);
        git(s, t, &["checkout", "-q", BRANCH]);
        git(s, t, &["reset", "-q", "--hard", &parent]);
        write("the thing\n", TITLE);
        git(s, t, &["push", "-q", "--force", "origin", BRANCH]);
        let head = git(s, t, &["rev-parse", "HEAD"]);
        git(s, t, &["checkout", "-q", "main"]);
        git(s, t, &["merge", "-q", "--squash", "feature/w-166"]);
        git(s, t, &["commit", "-q", "-m", "w-166 squashed"]);
        git(s, t, &["push", "-q", "origin", "main"]);
        git(s, t, &["push", "-q", "origin", "--delete", "feature/w-166"]);
        git(s, t, &["checkout", "-q", BRANCH]);
        (parent, head)
    }

    /// You put main under the PR's branch by hand and push it (a merge, so a conflict is solved too); its new head.
    pub fn updated_by_hand(&self, s: &Sandbox) -> String {
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        git(
            s,
            &self.teammate,
            &["merge", "-q", "-s", "ours", "--no-edit", "main"],
        );
        git(s, &self.teammate, &["push", "-q", "origin", BRANCH]);
        self.branch_head(s)
    }

    /// A teammate rebases the PR's branch onto main (b.txt written with `amend` in the same commit when given) and
    /// force-pushes it, also as PR `number`'s head; the new head. The remote serves any sha, so the old head can be
    /// fetched after the push.
    pub fn teammate_rebases(&self, s: &Sandbox, number: u32, amend: Option<&str>) -> String {
        git(
            s,
            &self.dir,
            &["config", "uploadpack.allowAnySHA1InWant", "true"],
        );
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        git(s, &self.teammate, &["rebase", "-q", "main"]);
        if let Some(text) = amend {
            std::fs::write(self.teammate.join("b.txt"), text).unwrap();
            git(
                s,
                &self.teammate,
                &["commit", "-q", "-a", "--amend", "--no-edit"],
            );
        }
        git(
            s,
            &self.teammate,
            &["push", "-q", "--force", "origin", BRANCH],
        );
        let pull = format!("HEAD:refs/pull/{number}/head");
        git(
            s,
            &self.teammate,
            &["push", "-q", "--force", "origin", &pull],
        );
        self.branch_head(s)
    }

    /// A teammate pushes one more commit to the PR's branch.
    pub fn teammate_pushes(&self, s: &Sandbox) -> String {
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        std::fs::write(self.teammate.join("mate.txt"), "from a teammate\n").unwrap();
        git(s, &self.teammate, &["add", "mate.txt"]);
        git(s, &self.teammate, &["commit", "-q", "-m", "teammate's fix"]);
        git(s, &self.teammate, &["push", "-q", "origin", BRANCH]);
        self.branch_head(s)
    }
}

/// The remote, its two branches and the sandbox's gitconfig.
pub fn remote(s: &Sandbox) -> Remote {
    let dir = testkit::git_remote(&s.home());
    std::fs::write(
        s.home().join(".gitconfig"),
        format!(
            "[user]\n\tname = Me\n\temail = me@example.test\n[init]\n\tdefaultBranch = main\n\
             [url \"{}\"]\n\tinsteadOf = https://github.com/acme/orders.git\n\
             \tinsteadOf = git@github.com:acme/orders.git\n\
             \tinsteadOf = https://ghe.test/acme/orders.git\n\
             \tinsteadOf = git@ghe.test:acme/orders.git\n",
            dir.display()
        ),
    )
    .unwrap();
    let teammate = s.home().join("teammate");
    std::fs::create_dir_all(&teammate).unwrap();
    git(s, &teammate, &["init", "-q", "-b", "main"]);
    git(
        s,
        &teammate,
        &["remote", "add", "origin", dir.to_str().unwrap()],
    );
    std::fs::write(teammate.join("a.txt"), "one\n").unwrap();
    git(s, &teammate, &["add", "a.txt"]);
    git(s, &teammate, &["commit", "-q", "-m", "first"]);
    git(s, &teammate, &["push", "-q", "origin", "main"]);
    git(s, &teammate, &["checkout", "-q", "-b", BRANCH]);
    std::fs::write(teammate.join("b.txt"), "the thing\n").unwrap();
    git(s, &teammate, &["add", "b.txt"]);
    git(s, &teammate, &["commit", "-q", "-m", TITLE]);
    git(s, &teammate, &["push", "-q", "origin", BRANCH]);
    let head = git(s, &teammate, &["rev-parse", "HEAD"]);
    Remote {
        dir,
        teammate,
        head,
    }
}

/// The picture of orders#167 with open findings, as a check sends it: the head is the remote's.
pub fn picture(head: &str, extra: Value) -> Value {
    let mut picture = json!({
        "key": "orders#167", "mine": true, "head": head, "base": "main", "branch": BRANCH, "title": TITLE,
        "findings": 1, "reviews": [{"by": "me", "state": "COMMENTED", "head": head, "mine": true}],
        "threads": [
            {"id": "t-1", "by": "ann", "name": "Ann", "path": "b.txt", "line": 1, "body": "why?"},
            {"id": "t-2", "by": "bob", "name": "Bob", "path": "b.txt", "line": 2, "body": "and this?"},
        ],
        "teammate_comments": 2,
    });
    for (name, value) in extra.as_object().expect("extra") {
        picture[name] = value.clone();
    }
    picture
}

/// Send pictures to prw; the answers.
pub fn send(s: &Sandbox, pictures: Vec<Value>) -> Value {
    let body = json!({"pictures": pictures}).to_string();
    let run = s.prw_with(&[], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

/// The kept row of a PR: its state word and its job.
pub fn kept(s: &Sandbox, key: &str) -> Value {
    let list = s.prw(&["state", "list", "pr", "--json"]).json();
    list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == key)
        .unwrap_or_else(|| panic!("no {key} kept"))
        .clone()
}

/// A new PR starts with Auto-push off; a world that stages a fix to see it pushed has it on, unless the test chose.
fn push_unless_chosen(s: &Sandbox) {
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let chosen: i64 = db
        .query_row(
            "SELECT count(*) FROM switches WHERE key = 'orders#167' AND name = 'auto_push'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    if chosen == 0 {
        let on = s.prw(&["switch", "orders#167", "auto_push", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
    }
}

/// The PR's worktree as `prw checkout` makes it, with `name` written and staged.
pub fn stage(s: &Sandbox, name: &str, text: &str) -> PathBuf {
    let run = s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = PathBuf::from(run.out.trim());
    std::fs::write(folder.join(name), text).unwrap();
    git(s, &folder, &["add", name]);
    push_unless_chosen(s);
    folder
}

pub fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "A")
        .env("GIT_AUTHOR_EMAIL", "a@example.test")
        .env("GIT_COMMITTER_NAME", "A")
        .env("GIT_COMMITTER_EMAIL", "a@example.test")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
