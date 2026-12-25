use crate::queueworld;
use prw_dev::cmds::shipdocs::checks::Refusal;
use prw_dev::cmds::shipdocs::diff::{Added, Diff};
use prw_dev::cmds::shipdocs::world::Real;
use prw_dev::cmds::shipdocs::{Ran, ShipDocs, World};
use prw_dev::pictures::realwords::Shown;
use prw_dev::Error;
use queueworld::git;
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const WT: &str = "/w/pr-watch-work/dev";
const FILE: &str = "/s/section.md";

fn old() -> String {
    format!(
        "## v1.2.3 · 2026-10-01\n\n### Old\n\n- **Fixed** {}.\n",
        ["old"; 30].join(" ")
    )
}

fn changelog() -> String {
    format!("# Changelog\n\nThe intro.\n\n{}", old())
}

fn section(words: usize, tag: &str) -> String {
    format!(
        "### A fix\n\n- {tag} Nothing changes for you, only a test. {}.\n",
        vec!["word"; words].join(" ")
    )
}

fn writing(text: &str, path: &str) -> Ran {
    let (ends, word) = (
        Regex::new(r"[.!?](?:\s|$)").unwrap(),
        Regex::new(r"\w+").unwrap(),
    );
    let mut long = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        for sentence in ends.split(line) {
            let count = word.find_iter(sentence).count();
            if count > 25 {
                long.push(format!("{path}:{}: {count} words", i + 1));
            }
        }
    }
    let out = if long.is_empty() {
        "no sentence over 25 words\n".to_string()
    } else {
        long.join("\n") + "\n"
    };
    Ran {
        status: i32::from(!long.is_empty()),
        out,
        err: String::new(),
    }
}

#[derive(Clone)]
enum WritingCheck {
    Real,
    Stub(Option<Ran>),
}

struct Made {
    folder: String,
    files: BTreeMap<String, String>,
    written: BTreeMap<String, String>,
    added: Result<Vec<Added>, String>,
    pictures: Result<Vec<String>, String>,
    shows: BTreeMap<String, Result<Vec<Shown>, String>>,
    check: WritingCheck,
}

impl Made {
    fn at(folder: &str) -> Made {
        let files = BTreeMap::from([(format!("{folder}/CHANGELOG.md"), changelog())]);
        Made {
            folder: folder.into(),
            files,
            written: BTreeMap::new(),
            added: Ok(Vec::new()),
            pictures: Ok(Vec::new()),
            shows: BTreeMap::new(),
            check: WritingCheck::Real,
        }
    }

    fn with(mut self, path: &str, text: &str) -> Made {
        self.files.insert(path.into(), text.into());
        self
    }

    fn adds(mut self, lines: &[(&str, usize, &str)]) -> Made {
        self.added = Ok(lines
            .iter()
            .map(|(file, n, text)| Added {
                name: file.to_string(),
                line: *n,
                text: text.to_string(),
            })
            .collect());
        self
    }

    fn ship(&mut self, section: Option<&str>) -> Result<(), String> {
        let folder = self.folder.clone();
        match section {
            Some(text) => {
                self.files.insert(FILE.into(), text.into());
                ShipDocs::run(
                    self,
                    &folder,
                    &["--changelog".to_string(), FILE.to_string()],
                )
                .map_err(|e| e.to_string())
            }
            None => ShipDocs::run(self, &folder, &[]).map_err(|e| e.to_string()),
        }
    }
}

impl World for Made {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn folder(&self) -> String {
        self.folder.clone()
    }
    fn read(&mut self, path: &str) -> Result<String, Error> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| Error::Failed(format!("no {path}")))
    }
    fn write(&mut self, path: &str, text: &str) -> Result<(), Error> {
        self.files.insert(path.into(), text.into());
        self.written.insert(path.into(), text.into());
        Ok(())
    }
    fn added(&mut self, _paths: &[&str]) -> Result<Vec<Added>, Error> {
        self.added.clone().map_err(Error::Failed)
    }
    fn pictures(&mut self) -> Result<Vec<String>, Error> {
        self.pictures.clone().map_err(Error::Failed)
    }
    fn shows(&mut self, picture: &str) -> Result<Vec<Shown>, Error> {
        self.shows
            .get(picture)
            .cloned()
            .unwrap_or(Ok(Vec::new()))
            .map_err(Error::Failed)
    }
    fn writing(&mut self, section: &str) -> Option<Ran> {
        match &self.check {
            WritingCheck::Stub(stub) => stub.clone(),
            WritingCheck::Real => Some(writing(&self.files[section], section)),
        }
    }
}

#[test]
fn a_section_goes_under_unreleased_and_past_sections_are_not_checked() {
    let mut w = Made::at(WT);
    assert_eq!(w.ship(Some(&section(25, "**Fixed**"))), Ok(()));
    let want = format!(
        "# Changelog\n\nThe intro.\n\n## Unreleased\n\n{}\n\n{}",
        section(25, "**Fixed**").trim(),
        old()
    );
    assert_eq!(
        w.written,
        BTreeMap::from([(format!("{WT}/CHANGELOG.md"), want)])
    );

    let next = "\u{feff}### Next\n\n- **Added** A thing.\n";
    assert_eq!(w.ship(Some(next)), Ok(()));
    let want = format!("# Changelog\n\nThe intro.\n\n## Unreleased\n\n### Next\n\n- **Added** A thing.\n\n{}\n\n{}", section(25, "**Fixed**").trim(), old());
    assert_eq!(w.written[&format!("{WT}/CHANGELOG.md")], want);

    let tight = format!(
        "# Changelog\n\n## Unreleased\n### Earlier\n\n- **Fixed** A.\n\n{}",
        old()
    );
    let mut w = Made::at(WT).with(&format!("{WT}/CHANGELOG.md"), &tight);
    assert_eq!(w.ship(Some(next)), Ok(()));
    let want = format!("# Changelog\n\n## Unreleased\n\n### Next\n\n- **Added** A thing.\n\n### Earlier\n\n- **Fixed** A.\n\n{}", old());
    assert_eq!(w.written[&format!("{WT}/CHANGELOG.md")], want);
}

#[test]
fn a_tests_or_tools_build_adds_no_section() {
    for folder in ["/w/testfix", "/w/testfix-fix", "/w/tools"] {
        let mut w = Made::at(folder);
        let said = w.ship(Some(&section(3, "**Fixed**"))).unwrap_err();
        assert_eq!(said, "ship-docs: a tests or tools build adds no CHANGELOG section: it waits for the next app release (nothing was written)");
        assert!(w.written.is_empty(), "{folder}");
    }
    for folder in ["/w/dev", "/w/bugs"] {
        let mut w = Made::at(folder);
        assert_eq!(w.ship(Some(&section(3, "**Fixed**"))), Ok(()), "{folder}");
        assert!(
            w.written.contains_key(&format!("{folder}/CHANGELOG.md")),
            "{folder}"
        );
    }
}

#[test]
fn a_long_sentence_an_untagged_line_and_the_hand_are_named_together_and_nothing_is_written() {
    let mut w = Made::at(WT);
    let said = w.ship(Some(&section(26, "**Fixed**"))).unwrap_err();
    assert!(
        said.starts_with("ship-docs: write the changelog section to the writing-std skill"),
        "{said}"
    );
    assert!(
        said.ends_with("\n\nSplit these sentences:\n  /s/section.md:3: 26 words"),
        "{said}"
    );
    assert!(w.written.is_empty());

    let mut w = Made::at(WT);
    let said = w.ship(Some(&section(5, "**Rules**"))).unwrap_err();
    assert!(
        said.starts_with(
            "ship-docs: under its \"### <title>\" a changelog section has only bullets"
        ),
        "{said}"
    );
    assert!(said.ends_with("These lines break it:\n  - **Rules** Nothing changes for you, only a test. word word word word word."), "{said}");
    assert!(!said.contains("Split these sentences"), "{said}");
    assert!(w.written.is_empty());

    let mut w = Made::at(WT).adds(&[("dashboard/native.css", 1, "a { cursor: pointer; }")]);
    let said = w.ship(Some(&section(26, "**Rules**"))).unwrap_err();
    let parts: Vec<&str> = said.split("\n\nship-docs: ").collect();
    assert_eq!(parts.len(), 3, "{said}");
    assert!(
        parts[0].ends_with("again:\n  dashboard/native.css:1: a { cursor: pointer; }"),
        "{said}"
    );
    assert!(
        parts[1].contains("These lines break it:\n  - **Rules** Nothing changes"),
        "{said}"
    );
    assert!(
        parts[2].ends_with("Split these sentences:\n  /s/section.md:3: 26 words"),
        "{said}"
    );
    assert!(w.written.is_empty());

    let said = w
        .ship(Some("### The rows\n\nA plain paragraph.\n"))
        .unwrap_err();
    assert!(
        said.contains("dashboard/native.css:1: a { cursor: pointer; }"),
        "{said}"
    );
    assert!(
        said.ends_with("These lines break it:\n  A plain paragraph."),
        "{said}"
    );
}

#[test]
fn a_writing_check_that_did_not_run_or_failed_is_a_refusal() {
    let ran = |check: Option<Ran>| {
        let mut w = Made::at(WT);
        w.check = WritingCheck::Stub(check);
        let said = w.ship(Some(&section(3, "**Fixed**"))).unwrap_err();
        assert!(w.written.is_empty(), "{said}");
        said
    };
    let said = ran(None);
    assert!(said.ends_with("\n\nprw writing check did not run: prw is not found, so the section cannot be checked."), "{said}");
    let said = ran(Some(Ran {
        status: 2,
        out: String::new(),
        err: "no such file\n".into(),
    }));
    assert!(
        said.ends_with("\n\nprw writing check failed (exit 2):\n  no such file"),
        "{said}"
    );
    assert!(!said.contains("Split these sentences"), "{said}");
    let said = ran(Some(Ran {
        status: 1,
        out: "a.md:3: 26 words\n".into(),
        err: "prw: 1 long\n".into(),
    }));
    assert!(
        said.ends_with("\n\nSplit these sentences:\n  a.md:3: 26 words"),
        "{said}"
    );
}

#[test]
fn a_line_written_into_the_changelog_by_hand_is_refused() {
    let mut w = Made::at(WT).with(
        &format!("{WT}/CHANGELOG.md"),
        &(changelog() + "A plain line.\n"),
    );
    let said = w.ship(Some(&section(3, "**Fixed**"))).unwrap_err();
    assert!(said.ends_with("These lines break it:\n  A plain line.\n(already in CHANGELOG.md: fix them there; nothing was written)"), "{said}");
    assert!(w.written.is_empty());
}

#[test]
fn the_hand_under_dashboard_is_refused_with_its_lines_in_order() {
    let mut w = Made::at(WT).adds(&[
        (
            "dashboard/ui/rows/rows.css",
            4,
            "button:hover { cursor: pointer; }",
        ),
        ("dashboard/index.html", 2, ".tile { CURSOR : Pointer; }"),
        ("dashboard/vendor/xterm.css", 1, ".x { cursor: pointer; }"),
        ("dashboard/ui/rows/rows.css", 3, ".grip { cursor: grab; }"),
    ]);
    let want = "ship-docs: this build sets the hand cursor (`cursor: pointer`). PR Watch feels like a Mac app: a plain control\n\
        has the arrow (DECISIONS.md), and tests/test_native.py fails on the hand after the release. A link has the hand\n\
        without it. Take these lines out, a mockup's `cursor: pointer` too, then run ship-docs again:\n  \
        dashboard/index.html:2: .tile { CURSOR : Pointer; }\n  dashboard/ui/rows/rows.css:4: button:hover { cursor: pointer; }";
    assert_eq!(w.ship(None).unwrap_err(), want);
    assert!(w.written.is_empty());
    let mut vendor = Made::at(WT).adds(&[("dashboard/vendor/x.css", 1, "a { cursor: pointer; }")]);
    assert_eq!(vendor.ship(None), Ok(()));
}

#[test]
fn a_picture_that_shows_a_real_word_or_cannot_be_read_is_refused() {
    let pictures = vec![
        "tests/looks/a.png".to_string(),
        "tests/looks/b.png".to_string(),
    ];
    let mut w = Made::at(WT);
    w.pictures = Ok(pictures.clone());
    let shown = vec![
        Shown {
            word: "XYZ-7829".to_string(),
            half: "the built half".to_string(),
        },
        Shown {
            word: "Lindqvist".to_string(),
            half: "the mockup half".to_string(),
        },
    ];
    w.shows.insert("tests/looks/a.png".into(), Ok(shown));
    let want = "ship-docs: tests/looks/a.png still shows real words, and PR Watch's tracked files keep none:\n  \
        XYZ-7829, in the built half\n  Lindqvist, in the mockup half\n\n\
        Draw it again with /t/board-window/target/release/prw-dev run side-by-side: --blur-built blurs the built half's words, and a word in\n\
        the mockup half goes in ~/.pr-watch-dev/neutral-words.local.txt (\"real = neutral\"), so it is swapped. Then run ship-docs\nagain.";
    assert_eq!(w.ship(None).unwrap_err(), want);
    assert!(w.written.is_empty());

    let mut w = Made::at(WT);
    w.pictures = Ok(pictures.clone());
    w.shows.insert(
        "tests/looks/b.png".into(),
        Err("readwords: Vision is not there".into()),
    );
    let want = "ship-docs: the words of tests/looks/b.png could not be read, so real names cannot be ruled out: readwords: Vision is not there";
    assert_eq!(w.ship(None).unwrap_err(), want);

    let mut clean = Made::at(WT);
    clean.pictures = Ok(pictures);
    assert_eq!(clean.ship(None), Ok(()));
}

const ROWS: &str = ".row { display: flex; }\n.row .name { cursor: default; }\n";
const PNG: [u8; 12] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];

fn put(wt: &Path, name: &str, data: impl AsRef<[u8]>) {
    fs::create_dir_all(wt.join(name).parent().unwrap()).unwrap();
    fs::write(wt.join(name), data).unwrap();
}

fn commit(wt: &Path, subject: &str) {
    git(wt, &["add", "-A"]);
    git(wt, &["commit", "-q", "-m", subject]);
}

fn built(name: &str, folder: &str) -> PathBuf {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("shipdocs-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let wt = tmp.join("pr-watch-work").join(folder);
    put(&wt, "dashboard/ui/rows/rows.css", ROWS);
    put(
        &wt,
        "dashboard/vendor/xterm.css",
        ".xterm { cursor: text; }\n",
    );
    git(&wt, &["init", "-q", "-b", "main"]);
    queueworld::identity(&wt);
    commit(&wt, "base");
    wt
}

#[test]
fn real_git_the_lines_a_build_adds() {
    let wt = built("lines", "dev");
    put(
        &wt,
        "dashboard/ui/my rows [2]/rows.css",
        ".a { color: red; }\n",
    );
    put(
        &wt,
        "dashboard/ui/old/old.css",
        ".old { cursor: pointer; }\n",
    );
    commit(&wt, "the item before");
    put(
        &wt,
        "dashboard/ui/rows/rows.css",
        format!("{ROWS}button {{ color: red; }}\nbutton:hover {{ cursor: pointer; }}\n"),
    );
    put(
        &wt,
        "dashboard/ui/my rows [2]/rows.css",
        ".a { color: red; }\n.b { cursor: pointer; }\n",
    );
    put(
        &wt,
        "dashboard/ui/pick/pick.js",
        "const css = `\n  .pick{cursor:pointer}\n`;\n",
    );
    put(
        &wt,
        "dashboard/index.html",
        "<style>\n.tile { CURSOR : Pointer; }\n</style>\n",
    );
    git(&wt, &["add", "dashboard/index.html"]);
    put(
        &wt,
        "dashboard/ui/new/new.css",
        ".c {}\x0c\n.d { cursor: pointer; }\n",
    );
    put(
        &wt,
        "dashboard/fonts/face.woff2",
        b"wOF2\0cursor: pointer\0",
    );
    put(
        &wt,
        "dashboard/vendor/xterm.css",
        ".xterm .link { cursor: pointer; }\n",
    );
    put(&wt, "mockups/rows/extra.css", ".row { cursor: pointer; }\n");
    let said = Refusal::hand(Diff::added(&wt, &["dashboard/"]).unwrap()).unwrap();
    let lines = [
        "dashboard/index.html:2: .tile { CURSOR : Pointer; }",
        "dashboard/ui/my rows [2]/rows.css:2: .b { cursor: pointer; }",
        "dashboard/ui/new/new.css:2: .d { cursor: pointer; }",
        "dashboard/ui/pick/pick.js:2: .pick{cursor:pointer}",
        "dashboard/ui/rows/rows.css:4: button:hover { cursor: pointer; }",
    ];
    assert_eq!(
        said.split("again:\n  ").nth(1),
        Some(lines.join("\n  ").as_str())
    );

    let wt = built("names", "dev");
    git(&wt, &["config", "diff.noprefix", "true"]);
    git(&wt, &["config", "diff.renames", "copies"]);
    put(
        &wt,
        "dashboard/ui/rows/rows.css",
        format!("{ROWS}button {{ cursor: pointer; }}\n"),
    );
    put(
        &wt,
        "dashboard/ui/copy/rows.css",
        format!("{ROWS}a {{ cursor: pointer; }}\n"),
    );
    git(&wt, &["add", "-A"]);
    let mut found: Vec<String> = Diff::added(&wt, &["dashboard/"])
        .unwrap()
        .iter()
        .map(|added| format!("{}:{}", added.name, added.line))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "dashboard/ui/copy/rows.css:1",
            "dashboard/ui/copy/rows.css:2",
            "dashboard/ui/copy/rows.css:3",
            "dashboard/ui/rows/rows.css:3"
        ]
    );

    let clean = built("clean", "dev");
    put(
        &clean,
        "dashboard/ui/rows/rows.css",
        format!("{ROWS}.row .grip {{ cursor: grab; }}\n"),
    );
    assert_eq!(
        Refusal::hand(Diff::added(&clean, &["dashboard/"]).unwrap()),
        None
    );
}

#[test]
fn real_git_the_builds_pictures() {
    let wt = built("pictures", "dev");
    put(&wt, ".gitignore", "/tests/looks/\n");
    let mut w = Real::at(Path::new("/t"), wt.to_str().unwrap());
    assert_eq!(w.pictures().unwrap(), Vec::<String>::new());
    put(&wt, "tests/looks/b.png", PNG);
    put(&wt, "tests/looks/a.png", "not a picture");
    put(&wt, "docs/using/shot.png", PNG);
    put(&wt, "tests/looks/c.png", PNG);
    assert_eq!(
        w.pictures().unwrap(),
        ["tests/looks/b.png", "tests/looks/c.png"]
    );
}

#[test]
fn missing_folder_is_an_error_for_looks_and_added() {
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("shipdocs-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&missing);
    assert!(Diff::looks(&missing).is_err());
    assert!(Diff::added(&missing, &["dashboard/"]).is_err());
}

#[test]
fn an_error_listing_pictures_or_added_lines_is_refused_and_writes_nothing() {
    let mut w = Made::at(WT);
    w.pictures = Err("fatal: not a git repository".into());
    let said = w.ship(Some(&section(3, "**Fixed**"))).unwrap_err();
    assert_eq!(
        said,
        "ship-docs: the build's new pictures and pages could not be listed, so real names cannot be ruled out: fatal: not a git repository"
    );
    assert!(w.written.is_empty());

    let mut w = Made::at(WT);
    w.added = Err("fatal: cannot change to '/missing'".into());
    let said = w.ship(Some(&section(3, "**Fixed**"))).unwrap_err();
    assert_eq!(
        said,
        "ship-docs: the build's new pictures and pages could not be listed, so real names cannot be ruled out: fatal: cannot change to '/missing'"
    );
    assert!(w.written.is_empty());
}

const PRW: &str = r#"#!/bin/sh
/usr/bin/awk -v f="$3" 'NF > 27 { printf "%s:%d: %d words\n", f, NR, NF - 2; bad = 1 } END { exit bad }' "$3"
"#;

#[test]
fn the_tool_writes_the_section_only_or_refuses_with_exit_1() {
    use std::os::unix::fs::PermissionsExt;
    let wt = built("tool", "bugs");
    let changelog = "# Changelog\n\nThe intro.\n\n## v1.0.0\n\n### Old\n\n- **Fixed** Old.\n";
    put(&wt, "CHANGELOG.md", changelog);
    commit(&wt, "docs");
    let bin = wt.parent().unwrap().join("bin");
    put(&bin, "prw", PRW);
    fs::set_permissions(bin.join("prw"), fs::Permissions::from_mode(0o755)).unwrap();
    let run = |args: &[&str]| {
        let mut tool = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        tool.args(["run", "ship-docs"])
            .args(args)
            .env("HOME", &bin)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("PR_WATCH_APP_BIN", "");
        let out = tool.env("PR_WATCH_TOOLS", "/t").output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let (folder, file) = (wt.to_str().unwrap(), |name: &str| {
        wt.join(name).to_str().unwrap().to_string()
    });

    put(
        &wt,
        "long.md",
        format!("### A fix\n\n- **Fixed** {}.\n", ["word"; 30].join(" ")),
    );
    let (status, err) = run(&[folder, "--changelog", &file("long.md")]);
    assert_eq!(status, Some(1), "{err}");
    assert!(
        err.starts_with("ship-docs: write the changelog section to the writing-std skill"),
        "{err}"
    );
    assert!(
        err.ends_with(&format!(
            "Split these sentences:\n  {}:3: 30 words\n",
            file("long.md")
        )),
        "{err}"
    );
    assert_eq!(
        fs::read_to_string(wt.join("CHANGELOG.md")).unwrap(),
        changelog
    );

    put(
        &wt,
        "section.md",
        "### A fix\n\n- **Fixed** The count is right again.\n",
    );
    let (status, err) = run(&[folder, "--changelog", &file("section.md")]);
    assert_eq!((status, err.as_str()), (Some(0), ""));
    let want = changelog.replace(
        "## v1.0.0",
        "## Unreleased\n\n### A fix\n\n- **Fixed** The count is right again.\n\n## v1.0.0",
    );
    assert_eq!(fs::read_to_string(wt.join("CHANGELOG.md")).unwrap(), want);

    let quiet_wt = built("tool-quiet", "tools");
    fs::create_dir_all(quiet_wt.join("x")).unwrap();
    let quiet = format!("{}/x/..", quiet_wt.to_str().unwrap());
    let (status, err) = run(&[&quiet, "--changelog", &file("section.md")]);
    assert_eq!(status, Some(1), "{err}");
    assert_eq!(err, "ship-docs: a tests or tools build adds no CHANGELOG section: it waits for the next app release (nothing was written)\n");
    assert_eq!(fs::read_to_string(wt.join("CHANGELOG.md")).unwrap(), want);

    let (status, err) = run(&[]);
    assert_eq!(
        (status, err.as_str()),
        (
            Some(1),
            "usage: prw-dev run ship-docs <worktree> [--changelog FILE]\n"
        )
    );
}
