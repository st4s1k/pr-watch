use super::*;
use serde_json::json;

fn found() -> Value {
    json!({"behind": 1, "version": "v1.261.16", "newVersion": "v1.261.17", "ref": "github.com/acme/prw",
        "autoUpdate": true, "dirty": [], "ahead": 0, "autoWait": null, "autoResult": null, "installing": null,
        "changes": [{"version": "v1.261.17", "date": "2026-11-23", "title": "v1.261.17",
            "lines": ["- Fixed the sweep"], "parts": [{"title": "Added", "lines": ["- A new pane"]}]}],
        "commits": []})
}

fn with(changes: &Value) -> Value {
    let mut status = found();
    for (key, value) in changes.as_object().unwrap() {
        status[key] = value.clone();
    }
    status
}

fn show(status: &Value) -> Show {
    Line(status).answer_typed().show
}

fn why(status: &Value) -> String {
    Line(status).answer_typed().why.unwrap_or_default()
}

fn note(title: &str, lines: &[&str], parts: &[(&str, &[&str])]) -> Note {
    let texts = |lines: &[&str]| lines.iter().map(ToString::to_string).collect();
    Note {
        title: title.into(),
        lines: texts(lines),
        parts: parts
            .iter()
            .map(|(title, lines)| NotePart {
                title: title.to_string(),
                lines: texts(lines),
            })
            .collect(),
        ..Note::default()
    }
}

#[test]
fn an_update_that_waits_shows_its_reason_and_no_button() {
    let waits = [
        (
            json!({"autoWait": {"release": "v1.261.17", "why": "a PR check still ran after 5 min; nothing was changed"}}),
            "a PR check still ran after 5 min; nothing was changed",
        ),
        (
            json!({"dirty": ["src/a.rs", "src/b.rs"]}),
            "Uncommitted changes: commit or stash them first.",
        ),
        (
            json!({"ahead": 2}),
            "2 local commits are not in v1.261.17: rebase or reset them first.",
        ),
        (
            json!({"autoResult": {"ok": false, "message": "Update not installed: the download failed"}}),
            "the download failed",
        ),
    ];
    for (status, reason) in waits {
        let status = with(&status);
        assert_eq!(show(&status), Show::Line, "{status}");
        assert_eq!(why(&status), reason, "{status}");
        assert_eq!(
            Line(&status).answer_typed().words,
            "v1.261.17 available",
            "{status}"
        );
    }
}

#[test]
fn auto_update_off_keeps_the_button_and_says_no_reason() {
    let off = with(&json!({"autoUpdate": false}));
    assert_eq!(show(&off), Show::Button);
    assert_eq!(why(&off), "");
    let blocked = with(&json!({"autoUpdate": false, "dirty": ["a.rs"]}));
    assert_eq!(
        show(&blocked),
        Show::Button,
        "a block does not turn it into a line"
    );
    assert_eq!(why(&blocked), "");
    assert_eq!(
        Line(&blocked).answer_typed().dialog.warnings,
        ["Uncommitted changes: commit or stash them first."],
        "the dialog still says it"
    );
}

#[test]
fn nothing_shows_when_the_update_comes_by_itself_or_there_is_none() {
    assert_eq!(show(&found()), Show::None, "auto-update on, nothing waits");
    let current = with(&json!({"behind": 0, "autoUpdate": false}));
    assert_eq!(show(&current), Show::None);
    let installing = with(&json!({"autoUpdate": false, "installing": {"version": "v1.261.17"}}));
    assert_eq!(show(&installing), Show::None, "an update that installs now");
    let finished = with(&json!({"autoResult": {"ok": true, "message": "PR Watch updated"}}));
    assert_eq!(
        show(&finished),
        Show::None,
        "a try that worked is no reason"
    );
}

#[test]
fn the_dialog_has_the_versions_the_notes_and_every_reason() {
    let status = with(&json!({"dirty": ["a.rs"], "ahead": 1,
        "autoWait": {"release": "v1.261.17", "why": "an update is already running"}}));
    let dialog = Line(&status).answer_typed().dialog;
    assert_eq!(
        dialog.sub,
        "v1.261.16 \u{2192} v1.261.17 \u{b7} the newest release on github.com/acme/prw"
    );
    assert_eq!(
        dialog.warnings,
        [
            "Uncommitted changes: commit or stash them first.",
            "1 local commit is not in v1.261.17: rebase or reset it first.",
            "an update is already running"
        ]
    );
    assert_eq!(
        dialog.notes,
        [note(
            "v1.261.17 \u{b7} 2026-11-23",
            &["- Fixed the sweep"],
            &[("Added", &["- A new pane"])]
        )]
    );
}

#[test]
fn a_bold_bullet_keeps_its_marks_for_the_window() {
    let status = with(&json!({}));
    let mut status = status;
    status["changes"][0]["lines"] = json!(["- **Added** Press `x`."]);
    let dialog = Line(&status).answer_typed().dialog;
    assert_eq!(dialog.notes[0].lines, ["- **Added** Press `x`."]);
}

#[test]
fn a_checkout_without_notes_lists_its_commits() {
    let status =
        with(&json!({"changes": [], "commits": [{"sha": "abc1234", "title": "Fix the sweep"}]}));
    let notes = Line(&status).answer_typed().dialog.notes;
    assert_eq!(notes, [note("Changes", &["abc1234 Fix the sweep"], &[])]);
}

#[test]
fn each_cause_shows_once() {
    let one = |status: &Value| Line(&with(status)).answer_typed().dialog.warnings;
    assert_eq!(
        one(&json!({"dirty": ["a.rs"]})),
        ["Uncommitted changes: commit or stash them first."]
    );
    assert_eq!(
        one(&json!({"ahead": 1})),
        ["1 local commit is not in v1.261.17: rebase or reset it first."]
    );
    assert_eq!(
        one(&json!({"autoResult": {"ok": false, "message": "the download failed"}})),
        ["the download failed"]
    );
    let both = one(
        &json!({"ahead": 1, "dirty": ["a.rs"], "autoResult": {"ok": false,
        "message": "Update not installed: 1 local commit is not in v1.261.17: rebase or reset it first."}}),
    );
    assert_eq!(
        both,
        [
            "Uncommitted changes: commit or stash them first.",
            "1 local commit is not in v1.261.17: rebase or reset it first."
        ]
    );
}

#[test]
fn bridge_migration_shows_update_button_even_when_auto_update_is_on() {
    let answer = Line(&with(&json!({"autoUpdate": true, "migrateToPlus": true}))).answer_typed();
    assert_eq!(answer.show, Show::Button);
    assert!(answer.migrate_to_plus);

    let current = Line(&with(&json!({
        "behind": 0,
        "autoUpdate": true,
        "migrateToPlus": true
    })))
    .answer_typed();
    assert_eq!(current.show, Show::None);
    assert!(current.migrate_to_plus);
}
