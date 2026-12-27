use prw_core::session::Kind;
use std::fs;
use std::path::Path;

use super::FIELDS;
use crate::table::SETTINGS;

const UNREAD: &[&str] = &[
    "auto_review.models.channel.model",
    "auto_review.models.channel.effort",
    "auto_review.models.channel.executor",
];

fn sources(dir: &Path, found: &mut Vec<String>) {
    let skip = ["target", "tests", "settings", "pages"];
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !skip.contains(&name.as_str()) {
                sources(&path, found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(fs::read_to_string(&path).unwrap());
        }
    }
}

#[test]
fn every_setting_is_read_by_code_outside_settings_and_pages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut code = Vec::new();
    for part in [
        "core",
        "features",
        "host",
        "cli",
        "pr-watch",
        "ticket-workflow",
    ] {
        sources(&root.join(part), &mut code);
    }
    let code = code.join("\n");
    let mut wrong = Vec::new();
    for field in &FIELDS {
        let last = field.key.rsplit('.').next().unwrap();
        let read = code.contains(&format!("\"{last}\""));
        let listed = UNREAD.contains(&field.key);
        if !read && !listed {
            wrong.push(format!(
                "{} is read by no code: use it or remove it",
                field.key
            ));
        }
        if read && listed {
            wrong.push(format!("{} is read now: take it off UNREAD", field.key));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_model_row_is_read_by_the_row_table() {
    let table =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../features/sessions/src/options.rs");
    let table = fs::read_to_string(table).unwrap();
    let mut wrong = Vec::new();
    for part in SETTINGS
        .iter()
        .flat_map(|setting| setting.parts.iter())
        .filter(|part| part.key.starts_with("auto_review.models."))
    {
        let row = part.key.split('.').nth(2).unwrap();
        let read = table.contains(&format!("\"{row}\""))
            || Kind::STARTED.iter().any(|kind| kind.model_row() == row);
        let listed = UNREAD.contains(&part.key);
        if !read && !listed {
            wrong.push(format!(
                "{}: `{row}` is read by no code: use it or remove it",
                part.key
            ));
        }
        if read && listed {
            wrong.push(format!("{} is read now: take it off UNREAD", part.key));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn chat_and_fix_have_model_rows() {
    for (name, row) in [("Chat (default for new chats)", "chat"), ("Fix", "fix")] {
        let setting = SETTINGS
            .iter()
            .find(|setting| setting.name == name)
            .unwrap_or_else(|| panic!("no row {name}"));
        let keys: Vec<&str> = setting.parts.iter().map(|part| part.key).collect();
        assert_eq!(
            keys,
            [
                format!("auto_review.models.{row}.model"),
                format!("auto_review.models.{row}.effort"),
                format!("auto_review.models.{row}.executor")
            ]
        );
    }
}

#[test]
fn solve_conflicts_help_describes_its_own_session() {
    let setting = SETTINGS
        .iter()
        .find(|setting| {
            setting
                .parts
                .iter()
                .any(|part| part.key == "solve_conflicts.on")
        })
        .expect("solve_conflicts.on row");
    assert!(!setting.more.contains("the PR's session"));
    assert_eq!(
        setting.help,
        "Start a session for a PR in conflict with main."
    );
    assert_eq!(
        setting.more,
        "It solves the conflict and PR Watch pushes. Off: a conflict waits for your Solve."
    );
}
