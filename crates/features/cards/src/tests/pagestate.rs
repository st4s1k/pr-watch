use prw_answers::errors::Summary;
use prw_answers::merged::{MergedFacts, MergedSource};
use prw_answers::panel::PanelTone;
use prw_answers::updates::UpdateStatus;
use prw_types::clock;
use serde_json::{json, Value};

use super::PageState;
use crate::cover::Cover;
use crate::pageheader::PageHeader;
use crate::panel::Panel;
use crate::reviewband::ReviewBand;
use crate::reviewqueue::ReviewQueue;

fn keys_of(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn the_whole_object_names_the_keys_of_a_merged_row_and_not_the_branch_there() {
    let state = PageState {
        header: PageHeader::default(),
        repos: Vec::new(),
        rest: json!({"title": "PR Watch"}),
        merged: MergedSource {
            mine: vec![MergedFacts::default()],
            prs: Vec::new(),
        },
        timeline: Vec::new(),
    };
    let whole = state.json();
    assert_eq!(
        keys_of(&whole["merged"]["mine"][0]),
        [
            "author",
            "authorName",
            "authorYou",
            "branch",
            "branchState",
            "branchTip",
            "byYou",
            "deploys",
            "fork",
            "hand",
            "mergedAt",
            "mergedBy",
            "moreCommits",
            "newCommits",
            "number",
            "refused",
            "repo",
            "title",
            "url",
            "usedBy"
        ]
    );
    assert_eq!(whole["merged"]["prs"], json!([]));
    assert_eq!(whole["title"], "PR Watch");
}

#[test]
fn a_header_with_no_fact_read_yet_gives_first_start_words() {
    let now = clock::parse("2026-11-23T12:00:00Z").unwrap();
    let header = PageHeader::default();
    let cards = json!({"myPrs": []});
    let panel = Panel::of_typed(&header, &[], &cards, &UpdateStatus::default(), now, true);
    assert!(!panel.configured);
    assert_eq!(panel.line, "Not set up yet");
    assert_eq!(panel.panel_line, "Not set up yet");
    assert_eq!(panel.tip, "PR Watch: Not set up yet");
    assert_eq!(panel.state.text, "");
    assert_eq!(panel.state.tone, PanelTone::Grey);
    assert!(!panel.state.off);
    assert_eq!(panel.hours.from, "08:00");
    assert_eq!(panel.hours.to, "19:00");
    assert_eq!(panel.hours.after_every, 3600);
    assert!(!panel.hours.on);
    assert!(panel.banner.is_none());
    assert!(panel.pause_note.is_none());
    assert!(panel.provider_note.is_none());
    assert_eq!(panel.check.head, ["No check yet", ""]);
    assert_eq!(panel.check.foot, "Manual: only Check now checks");
    assert!(Cover::typed(&header, &[], now).is_none());
    let bands = ReviewBand::window(&header, &[], now);
    assert!(bands.loading.is_none());
    assert_eq!(
        bands.none.as_deref(),
        Some("No repos watched yet. Add one with + on the Repos line.")
    );
    let queue = ReviewQueue::window_for(&header, &[], &cards, now, true);
    assert_eq!(queue.notes, Vec::<String>::new());
}

#[test]
fn status_json_header_keeps_every_named_key_and_drops_auto_merge() {
    let mut header = PageHeader::calm();
    header.errors = Some(Summary {
        open: 0,
        worst: None,
    });
    let state = PageState {
        header,
        repos: Vec::new(),
        rest: json!({
            "title": "PR Watch",
            "now": "2026-11-23T12:00:00Z",
            "myPrs": [],
            "limits": {"lockSlow": 300, "lockStuck": 600, "ageOld": 10800},
            "autoFix": {"on": true},
            "autoPush": {"on": true},
            "mineReview": {"on": true},
        }),
        merged: MergedSource::default(),
        timeline: Vec::new(),
    };
    let whole = state.json();
    assert!(whole.get("autoMerge").is_none());
    assert_eq!(
        keys_of(&whole),
        [
            "autoFix",
            "autoPush",
            "autoRebase",
            "autoReview",
            "background",
            "bothProviders",
            "cliSource",
            "configProblem",
            "configured",
            "errors",
            "github",
            "health",
            "limits",
            "loading",
            "merged",
            "mineReview",
            "myPrs",
            "now",
            "plusMigration",
            "providerNote",
            "repos",
            "timeline",
            "title",
            "watcher",
        ]
    );
    assert_eq!(
        keys_of(&whole["watcher"]),
        [
            "afterHours",
            "checking",
            "checks",
            "elsewhere",
            "interval",
            "last",
            "lastEnd",
            "lastFinished",
            "manual",
            "notify",
            "off",
            "pauseNote",
            "paused",
            "power",
            "running",
            "steps",
        ]
    );
    assert_eq!(
        keys_of(&whole["health"]),
        ["detail", "kind", "level", "text"]
    );
    assert_eq!(
        keys_of(&whole["autoReview"]),
        ["enabled", "hours", "maxLines", "maxPerDay", "today"]
    );
    assert_eq!(
        keys_of(&whole["autoReview"]["hours"]),
        ["active", "afterEvery", "from", "on", "text", "to"]
    );
    assert_eq!(
        keys_of(&whole["background"]),
        [
            "active",
            "asks",
            "atOnce",
            "atOnceMost",
            "failing",
            "held",
            "running",
            "runs",
            "wanted",
            "why",
        ]
    );
    assert_eq!(keys_of(&whole["autoRebase"]), ["on", "running"]);
    assert_eq!(keys_of(&whole["errors"]), ["open", "worst"]);
    assert_eq!(keys_of(&whole["cliSource"]), ["hover", "label"]);
}
