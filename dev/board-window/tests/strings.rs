// `prw-dev run strings [--staged]` (src/cmds/strings.rs): the personal and company strings check, with made-up words in a temp
// strings file (PRW_STRINGS_FILE) and a temp repo. It replaced tests/strings.sh, whose words were in the repo.
use std::path::{Path, PathBuf};
use std::process::Command;

struct World {
    repo: PathBuf,
    words: PathBuf,
}

fn git(repo: &Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
        cmd.env_remove(name); // a run from a git hook has git's own, and git here would follow them
    }
    assert!(cmd.output().unwrap().status.success(), "git {args:?}");
}

/// A temp repo (its dev/ is the tools folder) and a words file beside it
fn world(name: &str, words: &str) -> World {
    let top = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("strings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let repo = top.join("repo");
    std::fs::create_dir_all(repo.join("dev")).unwrap();
    git(&repo, &["init", "-q"]);
    let words_file = top.join("strings.txt");
    std::fs::write(&words_file, words).unwrap();
    World {
        repo,
        words: words_file,
    }
}

impl World {
    fn put(&self, path: &str, text: &str) {
        let file = self.repo.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn add(&self) {
        git(&self.repo, &["add", "-A"]);
    }

    /// `prw-dev run strings <args>`: (exit status, stdout and stderr)
    fn run(&self, args: &[&str]) -> (i32, String) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
            cmd.env_remove(name);
        }
        let out = cmd
            .args(["run", "strings"])
            .args(args)
            .env("PR_WATCH_TOOLS", self.repo.join("dev"))
            .env("PRW_STRINGS_FILE", &self.words)
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout).into_owned()
                + &String::from_utf8_lossy(&out.stderr),
        )
    }
}

const WORDS: &str = "# made-up words\nzorblax\n\nquuxcorp\n(^|[^0-9])777([^0-9]|$)\n";

#[test]
fn a_hit_is_printed_as_file_line_text_and_fails_a_clean_repo_passes() {
    let w = world("hit", WORDS);
    w.put("a.md", "nothing here\n");
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()));
    w.put("dev/notes/b.md", "fine\nasked ZORBLAX today\n");
    w.add();
    assert_eq!(
        w.run(&[]),
        (1, "dev/notes/b.md:2:asked ZORBLAX today\n".to_string()),
        "case does not matter"
    );
    w.put("c.md", "the quuxcorp repo\n");
    w.add();
    let (code, said) = w.run(&[]);
    assert_eq!(code, 1);
    assert_eq!(said.lines().count(), 2, "{said}");
}

#[test]
fn the_exempt_files_may_hold_the_words_and_the_user_id_only_as_a_number_of_its_own() {
    let w = world("exempt", WORDS);
    for path in [
        "support.json",
        "pic.png",
        "Cargo.lock",
        "crates/x/Cargo.lock",
    ] {
        w.put(path, "zorblax\n");
    }
    w.put("dashboard/vendor/min.js", "a=1777;b=7770;c=x777y\n");
    w.add();
    assert_eq!(
        w.run(&[]),
        (
            1,
            "dashboard/vendor/min.js:1:a=1777;b=7770;c=x777y\n".to_string()
        ),
        "777 inside x777y is a number of its own: letters are no digits"
    );
    w.put("dashboard/vendor/min.js", "a=1777;b=7770;c=17771\n");
    w.add();
    assert_eq!(
        w.run(&[]),
        (0, String::new()),
        "inside longer numbers it passes"
    );
    w.put("dev/a.txt", "PID = 777\n");
    w.add();
    assert_eq!(w.run(&[]).0, 1);
    w.put("presets/default-presets.json", "zorblax\n");
    w.add();
    assert!(
        w.run(&[])
            .1
            .contains("presets/default-presets.json:1:zorblax"),
        "no preset file is exempt any more"
    );
}

#[test]
fn staged_looks_at_the_index_not_the_working_tree() {
    let w = world("staged", WORDS);
    w.put("a.md", "clean\n");
    w.add();
    git(
        &w.repo,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=a@b.c",
            "commit",
            "-q",
            "-m",
            "start",
        ],
    );
    w.put("a.md", "zorblax\n"); // changed, not staged
    assert_eq!(w.run(&["--staged"]), (0, String::new()));
    assert_eq!(
        w.run(&[]).0,
        1,
        "without --staged the working tree is read: a tracked file edited and not staged is a hit"
    );
    w.add();
    assert_eq!(w.run(&["--staged"]).0, 1);
}

#[test]
fn no_words_file_or_one_with_no_word_fails_naming_the_path_to_make() {
    let w = world("nowords", WORDS);
    w.put("a.md", "clean\n");
    w.add();
    std::fs::remove_file(&w.words).unwrap();
    let (code, said) = w.run(&[]);
    assert_eq!(code, 1);
    assert!(
        said.contains(&format!("make {}", w.words.display())),
        "{said}"
    );
    std::fs::write(&w.words, "# only a comment\n\n").unwrap();
    let (code, said) = w.run(&[]);
    assert_eq!(code, 1);
    assert!(said.contains("holds no word"), "{said}");
}

#[test]
fn a_wrong_call_is_exit_2() {
    let w = world("usage", WORDS);
    let (code, said) = w.run(&["--all"]);
    assert_eq!(code, 2);
    assert!(
        said.contains("usage: prw-dev run strings [--staged]"),
        "{said}"
    );
}
