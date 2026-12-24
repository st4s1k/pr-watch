use std::path::{Path, PathBuf};
use std::process::Command;

struct World {
    repo: PathBuf,
    words: PathBuf,
    app: PathBuf,
}

fn git(repo: &Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args);
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
        cmd.env_remove(name);
    }
    assert!(cmd.output().unwrap().status.success(), "git {args:?}");
}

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
        app: top.join("app"),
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
            .env("PRW_STATE_DIR", &self.app)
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
        "pic.png",
        "Cargo.lock",
        "crates/x/Cargo.lock",
        "docs/screenshots.json",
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
    w.put("a.md", "zorblax\n");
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

const MADE_UP: &str = "<rss><channel><title>Acme Jira</title><item><title>[SHOP-8123] [BE] Hamster feed &amp; purple water bottle refill</title><key id=\"1\">SHOP-8123</key><summary>Hamster feed &amp; purple water bottle refill</summary></item></channel></rss>";

impl World {
    fn with_tickets(self) -> World {
        let tickets = self.app.join("tickets/api/SHOP-8123");
        std::fs::create_dir_all(&tickets).unwrap();
        std::fs::write(tickets.join("SHOP-8123.xml"), MADE_UP).unwrap();
        let config = serde_json::json!({"tickets_dir": self.app.join("tickets")});
        std::fs::write(self.app.join("config.json"), config.to_string()).unwrap();
        self
    }

    fn with_db(self) -> World {
        let db = prw_store::store::open(&self.app.join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                (
                    "tickets-read",
                    r#"{"rows": [{"key": "SHOP-8456", "title": "Teapot lids arrive without any wooden handle", "parent": {"key": "SHOP-8457", "title": "PR Watch shows every teapot lid twice"}}]}"#,
                ),
            )?;
            tx.exec(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                (
                    "note:finding:api#7",
                    r#"{"title": "Biscuit tin opens upside down"}"#,
                ),
            )?;
            Ok::<_, anyhow::Error>(())
        })
        .unwrap();
        self
    }
}

#[test]
fn four_words_in_a_row_of_a_real_title_are_a_hit_told_without_the_text() {
    let w = world("title", WORDS).with_tickets();
    w.put("a.md", "the purple water bottle\nHamster feed for all\n");
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()), "three words are no title");
    w.put(
        "dev/b.md",
        "fine\nsee \"Purple water-bottle: refill\" here\n",
    );
    w.put(
        "dev/c.md",
        "fine\n\nthe feed & purple\n  water bottle is wrapped\n",
    );
    w.add();
    assert_eq!(
        w.run(&[]),
        (
            1,
            "dev/b.md:2: words of a real ticket title\ndev/c.md:3: words of a real ticket title\n"
                .to_string()
        )
    );
}

#[test]
fn a_real_number_behind_any_ticket_prefix_is_a_hit() {
    let w = world("number", WORDS).with_tickets().with_db();
    w.put(
        "a.md",
        "ABC-8124 SHOP-81234 port 8123 ABC-123 RFC-8123 x-8123 9-8123\n",
    );
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()));
    w.put(
        "b.md",
        "fine\nABC-8123\nfix-stuck-8123\nteam_SHOP-8456_x and API-8457\n",
    );
    w.add();
    assert_eq!(
        w.run(&[]),
        (
            1,
            [2, 3, 4, 4]
                .map(|line| format!("b.md:{line}: a real ticket number\n"))
                .concat()
        )
    );
}

#[test]
fn the_apps_db_gives_titles_too_but_not_findings_nor_titles_about_pr_watch() {
    let w = world("db", WORDS).with_db();
    w.put(
        "a.md",
        "Biscuit tin opens upside down\nPR Watch shows every teapot lid twice\n",
    );
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()));
    w.put("b.md", "Teapot lids arrive without any handle\n");
    w.add();
    assert_eq!(
        w.run(&[]),
        (1, "b.md:1: words of a real ticket title\n".to_string())
    );
}

impl World {
    fn with_app_file(self, name: &str, bytes: &[u8]) -> World {
        std::fs::create_dir_all(&self.app).unwrap();
        std::fs::write(self.app.join(name), bytes).unwrap();
        self
    }
}

#[test]
fn a_config_that_is_no_json_fails_and_names_the_file() {
    let w = world("badconfig", WORDS).with_app_file("config.json", b"{ not json");
    w.put("a.md", "clean\n");
    w.add();
    let (code, said) = w.run(&[]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("strings: cannot read "), "{said}");
    assert!(
        said.contains(&w.app.join("config.json").display().to_string()),
        "{said}"
    );
}

#[test]
fn a_database_that_does_not_open_fails_and_names_the_file() {
    for (name, bytes) in [("garbage", &b"not a database"[..]), ("empty", &b""[..])] {
        let w = world(&format!("baddb{name}"), WORDS).with_app_file("pr-watch.db", bytes);
        w.put("a.md", "clean\n");
        w.add();
        let (code, said) = w.run(&[]);
        assert_eq!(code, 1, "{name}: {said}");
        assert!(said.contains("strings: cannot read "), "{name}: {said}");
        assert!(
            said.contains(&w.app.join("pr-watch.db").display().to_string()),
            "{name}: {said}"
        );
    }
}

#[test]
fn staged_fails_too_when_the_config_cannot_be_read() {
    let w = world("badconfigstaged", WORDS).with_app_file("config.json", b"{ not json");
    w.put("a.md", "clean\n");
    w.add();
    let (code, said) = w.run(&["--staged"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("strings: cannot read "), "{said}");
}

#[test]
fn no_app_folder_or_an_empty_one_passes_quietly() {
    let w = world("noapp", WORDS);
    w.put("a.md", "clean\n");
    w.add();
    assert!(!w.app.exists());
    assert_eq!(w.run(&[]), (0, String::new()), "no app folder");
    std::fs::create_dir_all(&w.app).unwrap();
    assert_eq!(
        w.run(&[]),
        (0, String::new()),
        "an app folder with no config and no database"
    );
}

#[test]
fn staged_reads_titles_in_the_index_of_the_files_that_change() {
    let w = world("titlestaged", WORDS).with_tickets();
    w.put("old.md", "purple water bottle refill\n");
    w.add();
    assert_eq!(w.run(&["--staged"]).0, 1, "a first commit counts whole");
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
    w.put("new.md", "clean\n");
    w.add();
    w.put("new.md", "SHOP-8123\n");
    assert_eq!(
        w.run(&["--staged"]),
        (0, String::new()),
        "a file the commit does not change is left to the whole check"
    );
    w.add();
    assert_eq!(
        w.run(&["--staged"]),
        (1, "new.md:1: a real ticket number\n".to_string())
    );
    assert_eq!(w.run(&[]).1.lines().count(), 2);
}

#[test]
fn a_word_with_a_word_border_is_found() {
    let w = world("border", "\\bzorb\\b\n");
    w.put("a.md", "zorblax\n");
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()));
    w.put("b.md", "the zorb team\n");
    w.add();
    assert_eq!(w.run(&[]), (1, "b.md:1:the zorb team\n".to_string()));
}

#[test]
fn a_phone_number_is_a_hit_with_no_tickets_folder_and_is_not_told() {
    let w = world("phone", WORDS);
    w.put(
        "a.md",
        "at +1700000000000000, 0123456789, 1.012345678, x012345678 and +0200\n",
    );
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()));
    let (world, local) = ("12345678", "2345678");
    w.put("b.json", &format!("{{\n  \"phone\": \"+999{world}\"\n}}\n"));
    w.put("c.md", &format!("call 01{local}.\n"));
    w.add();
    let both = "b.json:2: a phone number\nc.md:1: a phone number\n".to_string();
    assert_eq!(w.run(&[]), (1, both.clone()));
    assert_eq!(w.run(&["--staged"]), (1, both));
}

#[test]
fn a_maintainer_quote_fails_in_any_tracked_markdown_and_passes_in_test_folders() {
    let w = world("quotes", WORDS);
    w.put(
        "dev/board-window/tests/sample.md",
        "The maintainer (2026-01-02): \"exempt test passes\".\n",
    );
    w.put(
        "dev/board-window/fixtures/sample.md",
        "The maintainer said: \"exempt fixture passes\".\n",
    );
    w.add();
    assert_eq!(w.run(&[]), (0, String::new()));
    w.put(
        "notes/other.md",
        "Fine.\nThe maintainer said: \"tracked markdown fails\".\n",
    );
    w.add();
    assert_eq!(
        w.run(&[]),
        (1, "notes/other.md:2: quote of the maintainer\n".to_string())
    );
}

#[test]
fn a_word_hit_and_an_unreadable_app_file_both_appear_in_the_output() {
    let w = world("both", WORDS).with_app_file("config.json", b"{ not json");
    w.put("a.md", "found zorblax here\n");
    w.add();
    let (code, said) = w.run(&[]);
    assert_eq!(code, 1, "{said}");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    assert_eq!(lines[0], "a.md:1:found zorblax here");
    assert!(lines[1].contains("strings: cannot read "), "{said}");
    assert!(
        lines[1].contains(&w.app.join("config.json").display().to_string()),
        "{said}"
    );
}
