use std::fs;

use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use regex::Regex;
use serde_json::{json, Value};

use crate::cards::tests::FakeParts;
use crate::cards::CardRoutes;

fn seen(ctx: &mut Ctx, key: &str, pic: &Picture, to: Pr) {
    keep::Keep::on(ctx.conn)
        .put_picture(PR, key, ctx.now, &serde_json::to_string(pic).unwrap())
        .unwrap();
    PullRequest::first_seen(ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(ctx, key).unwrap();
    pr.enter(ctx, Pr::InReview, Who::App, "open").unwrap();
    if to == Pr::Merged {
        let pr = PullRequest::load(ctx, key).unwrap();
        pr.enter(ctx, Pr::Merged, Who::Check, "merged").unwrap();
    }
}

fn state() -> Value {
    let dir = std::env::temp_dir().join(format!("prw-cardfields-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::now();
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: prw_store::check::AutoWork::default(),
        auto_branch: prw_store::check::AutoBranch::default(),
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
    for (key, mine, author, to) in [
        ("orders#1", true, "me", Pr::InReview),
        ("orders#2", false, "ann", Pr::InReview),
        ("orders#3", true, "me", Pr::Merged),
    ] {
        let pic = Picture {
            key: key.into(),
            mine,
            author: author.into(),
            merged: to == Pr::Merged,
            merged_by: "me".into(),
            ..Picture::default()
        };
        seen(&mut ctx, key, &pic, to);
    }
    drop(conn);
    let parts = FakeParts::new();
    let (_, answer) = CardRoutes::read_state(&state_dir, &reg, &parts, None).unwrap();
    let _ = fs::remove_dir_all(&dir);
    answer
}

const VIEWS: &str = include_str!("cardfields.txt");

struct Objects {
    own: Vec<String>,
    teammate: Vec<String>,
    merged: Vec<String>,
    answer: Vec<String>,
}

impl Objects {
    fn read() -> Self {
        let answer = state();
        let keys = |value: &Value| -> Vec<String> {
            value
                .as_object()
                .map(|object| object.keys().cloned().collect())
                .unwrap_or_default()
        };
        let own = keys(&answer["myPrs"][0]);
        let teammate = keys(&answer["repos"][0]["prs"][0]);
        let merged = keys(&answer["merged"]["mine"][0]);
        assert!(
            !own.is_empty() && !teammate.is_empty() && !merged.is_empty(),
            "the world holds one PR of each kind: {answer}"
        );
        Self {
            own,
            teammate,
            merged,
            answer: keys(&answer),
        }
    }

    fn of(&self, kinds: &[&str]) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        for kind in kinds {
            let list = match *kind {
                "own" => &self.own,
                "teammate" => &self.teammate,
                "merged" => &self.merged,
                _ => continue,
            };
            found.extend(list.iter().map(String::as_str));
        }
        found
    }
}

fn view_files() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cards/src");
    let mut files: Vec<(String, String)> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "rs"))
        .map(|entry| {
            let text = fs::read_to_string(entry.path()).unwrap();
            (entry.file_name().to_string_lossy().to_string(), text)
        })
        .collect();
    files.sort();
    files
}

fn reads_of(receivers: &str, text: &str) -> Vec<(usize, String)> {
    let pattern =
        format!(r#"(?:^|[^\w.])((?:\w+\.)*{receivers})\s*\[\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*\]"#);
    let found = Regex::new(&pattern).unwrap();
    text.lines()
        .enumerate()
        .flat_map(|(at, line)| {
            found
                .captures_iter(line)
                .map(|hit| (at + 1, hit[2].to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn unknown(table: &str, files: &[(String, String)], objects: &Objects) -> Vec<String> {
    let listed: Vec<(&str, Vec<&str>)> = table
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut words = line.split_whitespace();
            (words.next().unwrap(), words.collect())
        })
        .collect();
    let mut wrong = Vec::new();
    for (name, text) in files {
        let Some((_, kinds)) = listed.iter().find(|(file, _)| file == name) else {
            wrong.push(format!(
                "{name} is a view file the table does not list: say which object it reads"
            ));
            continue;
        };
        let keys = objects.of(kinds);
        let mut seen: Vec<(String, usize, String)> = Vec::new();
        if !kinds.contains(&"other") {
            let mut card = r"pr(?:\.0)?".to_string();
            if kinds.contains(&"self") {
                card.push_str(r"|self(?:\.0)?");
            }
            for (line, key) in reads_of(&format!("(?:{card})"), text) {
                seen.push(("card".to_string(), line, key));
            }
            for (line, key) in reads_of("answer", text) {
                seen.push(("answer".to_string(), line, key));
            }
        }
        for (what, line, key) in seen {
            let known = if what == "answer" {
                kinds.contains(&"answer") && objects.answer.contains(&key)
            } else {
                keys.contains(&key.as_str())
            };
            if !known {
                wrong.push(format!(
                    "{name}:{line} reads {what}[\"{key}\"], which the {} object does not carry",
                    kinds.join("/")
                ));
            }
        }
    }
    for (file, _) in &listed {
        if !files.iter().any(|(name, _)| name == file) {
            wrong.push(format!("the table lists {file}, which is no view file"));
        }
    }
    wrong
}

#[test]
fn every_first_level_key_a_view_reads_is_carried_by_the_object_it_reads() {
    let wrong = unknown(VIEWS, &view_files(), &Objects::read());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn small() -> Objects {
    let words = |list: &[&str]| list.iter().map(ToString::to_string).collect();
    Objects {
        own: words(&["head"]),
        teammate: words(&["level"]),
        merged: words(&["mergedAt"]),
        answer: words(&["watcher"]),
    }
}

#[test]
fn a_made_up_key_is_named_with_its_file_and_line() {
    let files = [(
        "minemade.rs".to_string(),
        "fn a(&self) {\n    let one = self.pr[\"head\"].clone();\n    let two = self.pr[\"madeUp\"].clone();\n    let three = answer[\"watcher\"].clone();\n}\n".to_string(),
    )];
    assert_eq!(
        unknown("minemade.rs own answer\n", &files, &small()),
        ["minemade.rs:3 reads card[\"madeUp\"], which the own/answer object does not carry"]
    );
}

#[test]
fn a_view_file_the_table_does_not_list_fails_and_so_does_a_listed_file_that_is_gone() {
    let files = [("minenew.rs".to_string(), String::new())];
    assert_eq!(
        unknown("minegone.rs own\n", &files, &small()),
        [
            "minenew.rs is a view file the table does not list: say which object it reads",
            "the table lists minegone.rs, which is no view file"
        ]
    );
}
