#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use testkit::Sandbox;

pub const BRANCH: &str = "feature/x-167";
pub const TITLE: &str = "ORD-5 Add the thing";
pub const PARENT: &str = "feature/w-166";
pub const STACK: &str = "feature/y-168";
pub const STACK_TITLE: &str = "ORD-6 Add the other thing";

pub fn git(s: &Sandbox, dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("HOME", s.home())
        .env_remove("PR_WATCH_DEV_HOME")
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

pub struct Remote {
    pub dir: PathBuf,
    pub teammate: PathBuf,
    pub head: String,
}

pub struct OnParent {
    pub parent: String,
    pub head: String,
}

impl Remote {
    pub fn branch_head(&self, s: &Sandbox) -> String {
        git(
            s,
            &self.dir,
            &["rev-parse", &format!("refs/heads/{BRANCH}")],
        )
    }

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

    pub fn file(&self, s: &Sandbox, name: &str) -> String {
        git(
            s,
            &self.dir,
            &["show", &format!("refs/heads/{BRANCH}:{name}")],
        )
    }

    pub fn head_of(&self, s: &Sandbox, branch: &str) -> String {
        git(
            s,
            &self.dir,
            &["rev-parse", &format!("refs/heads/{branch}")],
        )
    }

    pub fn deletes(&self, s: &Sandbox, branch: &str) {
        git(s, &self.dir, &["branch", "-q", "-D", branch]);
    }

    pub fn has_branch(&self, s: &Sandbox, branch: &str) -> bool {
        let refs = format!("refs/heads/{branch}");
        !git(s, &self.dir, &["for-each-ref", &refs]).is_empty()
    }

    pub fn commits_over(&self, s: &Sandbox, base: &str, branch: &str) -> usize {
        let range = format!("refs/heads/{base}..refs/heads/{branch}");
        git(s, &self.dir, &["rev-list", "--count", &range])
            .parse()
            .unwrap()
    }

    pub fn file_of(&self, s: &Sandbox, branch: &str, name: &str) -> String {
        git(
            s,
            &self.dir,
            &["show", &format!("refs/heads/{branch}:{name}")],
        )
    }

    pub fn main_moves(&self, s: &Sandbox, name: &str, text: &str) -> String {
        git(s, &self.teammate, &["checkout", "-q", "main"]);
        std::fs::write(self.teammate.join(name), text).unwrap();
        git(s, &self.teammate, &["add", name]);
        git(s, &self.teammate, &["commit", "-q", "-m", "main moves"]);
        git(s, &self.teammate, &["push", "-q", "origin", "main"]);
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        self.head_of(s, "main")
    }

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

    pub fn built_on_parent(&self, s: &Sandbox) -> OnParent {
        let t = &self.teammate;
        let write = |text: &str, message: &str| {
            std::fs::write(t.join("b.txt"), text).unwrap();
            git(s, t, &["add", "b.txt"]);
            git(s, t, &["commit", "-q", "-m", message]);
        };
        git(s, t, &["checkout", "-q", "-B", PARENT, "main"]);
        write("draft\n", "draft");
        write("the base\n", "the base");
        git(s, t, &["push", "-q", "origin", PARENT]);
        let parent = git(s, t, &["rev-parse", "HEAD"]);
        git(s, t, &["checkout", "-q", BRANCH]);
        git(s, t, &["reset", "-q", "--hard", &parent]);
        write("the thing\n", TITLE);
        git(s, t, &["push", "-q", "--force", "origin", BRANCH]);
        let head = git(s, t, &["rev-parse", "HEAD"]);
        OnParent { parent, head }
    }

    pub fn parent_is_rebased(&self, s: &Sandbox) -> String {
        let t = &self.teammate;
        self.main_moves(s, "c.txt", "from main\n");
        git(s, t, &["checkout", "-q", PARENT]);
        git(s, t, &["rebase", "-q", "main"]);
        git(s, t, &["push", "-q", "--force", "origin", PARENT]);
        self.head_of(s, PARENT)
    }

    pub fn parent_is_amended(&self, s: &Sandbox, parent: &str) -> String {
        let t = &self.teammate;
        git(s, t, &["checkout", "-q", PARENT]);
        git(s, t, &["reset", "-q", "--soft", "main"]);
        git(s, t, &["commit", "-q", "-m", "the base"]);
        git(s, t, &["push", "-q", "--force", "origin", PARENT]);
        git(s, t, &["checkout", "-q", BRANCH]);
        git(s, t, &["rebase", "-q", "--onto", PARENT, parent]);
        git(s, t, &["push", "-q", "--force", "origin", BRANCH]);
        self.branch_head(s)
    }

    pub fn parent_is_squash_merged(&self, s: &Sandbox) {
        let t = &self.teammate;
        git(s, t, &["checkout", "-q", "main"]);
        git(s, t, &["merge", "-q", "--squash", PARENT]);
        git(s, t, &["commit", "-q", "-m", "w-166 squashed"]);
        git(s, t, &["push", "-q", "origin", "main"]);
        git(s, t, &["push", "-q", "origin", "--delete", PARENT]);
        git(s, t, &["checkout", "-q", BRANCH]);
    }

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

    pub fn teammate_pushes(&self, s: &Sandbox) -> String {
        git(s, &self.teammate, &["checkout", "-q", BRANCH]);
        std::fs::write(self.teammate.join("mate.txt"), "from a teammate\n").unwrap();
        git(s, &self.teammate, &["add", "mate.txt"]);
        git(s, &self.teammate, &["commit", "-q", "-m", "teammate's fix"]);
        git(s, &self.teammate, &["push", "-q", "origin", BRANCH]);
        self.branch_head(s)
    }
}

pub fn remote(s: &Sandbox) -> Remote {
    let dir = testkit::git_remote(&s.home());
    let url = dir.to_string_lossy().replace('\\', "/");
    std::fs::write(
        s.home().join(".gitconfig"),
        format!(
            "[user]\n\tname = Me\n\temail = me@example.test\n[init]\n\tdefaultBranch = main\n\
             [core]\n\tautocrlf = false\n\
             [url \"{url}\"]\n\tinsteadOf = https://github.com/acme/orders.git\n\
             \tinsteadOf = git@github.com:acme/orders.git\n\
             \tinsteadOf = https://ghe.test/acme/orders.git\n\
             \tinsteadOf = git@ghe.test:acme/orders.git\n",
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

pub fn picture(head: &str, extra: &Value) -> Value {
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

pub fn send(s: &Sandbox, pictures: &[Value]) -> Value {
    let body = json!({"pictures": pictures}).to_string();
    let run = s.prw_with(&[], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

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

pub fn keep_auto_push(s: &Sandbox, on: bool) {
    seed_auto_push(s, "REPLACE", on);
}

fn seed_auto_push(s: &Sandbox, or: &str, on: bool) {
    let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
    let insert = format!(
        "INSERT OR {or} INTO switches (key, name, value) VALUES ('orders#167', 'auto_push', ?1)"
    );
    db.write(|tx| tx.exec(&insert, [on])).unwrap();
}

pub fn stage(s: &Sandbox, name: &str, text: &str) -> PathBuf {
    let run = s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = PathBuf::from(run.out.trim());
    std::fs::write(folder.join(name), text).unwrap();
    git(s, &folder, &["add", name]);
    seed_auto_push(s, "IGNORE", true);
    folder
}

pub fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "core.autocrlf=false"])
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
