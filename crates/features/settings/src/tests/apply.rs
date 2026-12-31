use super::{Apply, READ_STARTS_WITH, UNDO_BY};
use crate::refcommits::RefCommits;
use prw_core::git::{Failed, MockGit};
use prw_core::githost::MockGitHost;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn world(name: &str, config: &Value) -> StateDir {
    let folder = fresh_dir(&format!("prw-usageset-{name}"));
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn saved(state_dir: &StateDir) -> Value {
    serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).expect("config.json")
}

fn set(state_dir: &StateDir, key: &str, value: &str) -> Value {
    Apply::of(state_dir).set(key, &json!(value), "test: usage")
}

fn github_answering(meanwhile: impl Fn() + Send + 'static) -> MockGitHost {
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(move |_| {
        meanwhile();
        Ok("me".parse().ok())
    });
    account.expect_unreadable().returning(|_, _| None);
    account
}

#[test]
fn a_limit_picked_from_the_list_is_saved_as_a_number() {
    let state_dir = world("share", &json!({"me": "me", "usage": {"read": true}}));
    for (key, value) in [
        ("usage.week", "20"),
        ("usage.window", "5"),
        ("usage.stop_week", "90"),
        ("usage.stop_window", "70"),
    ] {
        let done = set(&state_dir, key, value);
        assert_eq!(done["ok"], json!(true), "{key}: {done}");
    }
    let usage = saved(&state_dir)["usage"].clone();
    assert_eq!(
        usage,
        json!({"read": true, "week": 20, "window": 5, "stop_week": 90, "stop_window": 70})
    );
}

#[test]
fn a_limit_off_the_list_is_refused_with_the_choices_and_nothing_is_saved() {
    let state_dir = world("off-list", &json!({"me": "me", "usage": {"week": 20}}));
    let done = set(&state_dir, "usage.week", "25");
    assert_eq!(done["ok"], json!(false));
    assert_eq!(
        done["errors"]["usage.week"],
        json!("5, 10, 20, 30 or 50 %, or empty for no limit")
    );
    let done = set(&state_dir, "usage.stop_week", "50");
    assert_eq!(
        done["errors"]["usage.stop_week"],
        json!("70, 80 or 90 %, or empty for off")
    );
    assert_eq!(saved(&state_dir)["usage"], json!({"week": 20}));
}

#[test]
fn an_empty_value_clears_the_limit_to_none() {
    let state_dir = world(
        "clear",
        &json!({"me": "me", "usage": {"week": 20, "stop_week": 90}}),
    );
    assert_eq!(set(&state_dir, "usage.week", "")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"], json!({"stop_week": 90}));
}

#[test]
fn a_switch_is_saved_as_on_or_off_and_nothing_else_is() {
    let state_dir = world("switch", &json!({"me": "me", "usage": {}}));
    assert_eq!(set(&state_dir, "usage.resume", "true")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["resume"], json!(true));
    assert_eq!(set(&state_dir, "usage.resume", "false")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["resume"], json!(false));
    let done = set(&state_dir, "usage.resume", "maybe");
    assert_eq!(done["errors"]["usage.resume"], json!("on or off"));
    assert_eq!(saved(&state_dir)["usage"]["resume"], json!(false));
}

#[test]
fn the_gap_is_zero_to_hundred_or_empty() {
    let state_dir = world("gap", &json!({"me": "me", "usage": {}}));
    assert_eq!(set(&state_dir, "usage.gap", "0")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(0));
    assert_eq!(set(&state_dir, "usage.gap", "2.5")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(2.5));
    assert_eq!(set(&state_dir, "usage.gap", "3")["ok"], json!(true));
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(3));
    for bad in ["-1", "101", "a bit"] {
        let done = set(&state_dir, "usage.gap", bad);
        assert_eq!(
            done["errors"]["usage.gap"],
            json!("a number from 0 to 100, in % of your week, or empty for the default"),
            "{bad}"
        );
    }
    assert_eq!(saved(&state_dir)["usage"]["gap"], json!(3));
    assert_eq!(set(&state_dir, "usage.gap", "")["ok"], json!(true));
    assert!(saved(&state_dir)["usage"].get("gap").is_none());
}

#[test]
fn pace_gate_keys_save_valid_values_and_refuse_out_of_bounds() {
    let state_dir = world("pace-keys", &json!({"me": "me", "usage": {}}));
    for (key, value, expected) in [
        ("usage.mode", "calendar", json!("calendar")),
        ("usage.follow_line", "true", json!(true)),
        ("usage.points", "-12.5", json!(-12.5)),
        ("usage.keep_day", "8", json!(8)),
        ("usage.pause_start", "2.5", json!(2.5)),
        ("usage.corner", "1.5", json!(1.5)),
        ("usage.spend", "10", json!(10)),
        ("usage.spend_at", "1793800000", json!(1_793_800_000)),
        ("usage.spend_end", "1793803600", json!(1_793_803_600)),
    ] {
        let done = set(&state_dir, key, value);
        assert_eq!(done["ok"], json!(true), "{key}: {done}");
        let field = key.strip_prefix("usage.").unwrap();
        assert_eq!(saved(&state_dir)["usage"][field], expected, "{key}");
    }
    assert_eq!(set(&state_dir, "usage.mode", "bad")["ok"], json!(false));
    assert_eq!(set(&state_dir, "usage.corner", "11")["ok"], json!(false));
    assert_eq!(set(&state_dir, "usage.spend", "55")["ok"], json!(false));
    assert_eq!(set(&state_dir, "usage.points", "60")["ok"], json!(false));
    assert_eq!(set(&state_dir, "usage.spend_at", "")["ok"], json!(true));
    assert!(saved(&state_dir)["usage"].get("spend_at").is_none());
}

#[test]
fn turning_the_read_on_with_no_limit_set_starts_with_the_page_s_limits() {
    let state_dir = world("starts", &json!({"me": "me", "usage": {"read": false}}));
    assert_eq!(set(&state_dir, "usage.read", "true")["ok"], json!(true));
    let usage = saved(&state_dir)["usage"].clone();
    assert_eq!(usage["read"], json!(true));
    assert!(usage.get("week").is_none(), "{usage}");
    assert!(usage.get("window").is_none(), "{usage}");
    for (key, value) in READ_STARTS_WITH {
        assert_eq!(usage[key], json!(value), "{key}");
    }
}

#[test]
fn turning_the_read_on_keeps_a_limit_that_was_set() {
    let state_dir = world(
        "keeps",
        &json!({"me": "me", "usage": {"read": false, "stop_window": 80}}),
    );
    set(&state_dir, "usage.read", "true");
    assert_eq!(
        saved(&state_dir)["usage"],
        json!({"read": true, "stop_window": 80})
    );
}

#[test]
fn saving_spend_at_atomically_clears_spend_end() {
    let state_dir = world(
        "spend-atomic",
        &json!({"me": "me", "usage": {"read": true, "spend": 10, "spend_end": 1_795_445_400}}),
    );
    let picked = set(&state_dir, "usage.spend_at", "1795452600");
    assert_eq!(picked["ok"], json!(true), "{picked}");
    let after_pick = saved(&state_dir)["usage"].clone();
    assert_eq!(after_pick["spend_at"], json!(1_795_452_600));
    assert!(after_pick.get("spend_end").is_none(), "{after_pick}");

    let cleared = set(&state_dir, "usage.spend_at", "");
    assert_eq!(cleared["ok"], json!(true), "{cleared}");
    let after_clear = saved(&state_dir)["usage"].clone();
    assert!(after_clear.get("spend_at").is_none(), "{after_clear}");
    assert!(after_clear.get("spend_end").is_none(), "{after_clear}");
}

#[test]
fn a_key_the_usage_block_does_not_have_is_not_a_setting() {
    let state_dir = world("unknown", &json!({"me": "me"}));
    let done = set(&state_dir, "usage.colour", "red");
    assert_eq!(done["errors"]["usage.colour"], json!("not a setting"));
}

fn set_part(state_dir: &StateDir, key: &str, value: &Value) -> Value {
    let _standins = crate::standins::StandIns::both_signed_in();
    Apply::of(state_dir).set(key, value, "test: part")
}

#[test]
fn a_switch_of_the_table_is_saved_as_on_or_off_and_anything_else_is_refused() {
    let state_dir = world("table-switch", &json!({"me": "me"}));
    for (sent, kept) in [
        (json!("true"), true),
        (json!("false"), false),
        (json!("on"), true),
        (json!("off"), false),
        (json!(true), true),
    ] {
        let done = set_part(&state_dir, "auto_fix.on", &sent);
        assert_eq!(done["ok"], json!(true), "{sent}: {done}");
        assert_eq!(saved(&state_dir)["auto_fix"]["on"], json!(kept), "{sent}");
    }
    let done = set_part(&state_dir, "auto_fix.on", &json!("maybe"));
    assert_eq!(done["errors"]["auto_fix.on"], json!("on or off"));
    assert_eq!(saved(&state_dir)["auto_fix"]["on"], json!(true));
    let done = set_part(&state_dir, "working_hours.on", &json!("true"));
    assert_eq!(done["ok"], json!(true));
    assert_eq!(saved(&state_dir)["working_hours"]["on"], json!(true));
}

#[test]
fn a_pick_of_the_table_takes_one_of_its_choices_and_empty_clears_it() {
    let state_dir = world("pick", &json!({"me": "me"}));
    let key = "auto_review.models.full.model";
    let done = set_part(&state_dir, key, &json!("opus"));
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(
        saved(&state_dir)["auto_review"]["models"]["claude"]["full"]["model"],
        json!("opus")
    );
    let done = set_part(&state_dir, key, &json!("gpt"));
    assert_eq!(done["errors"][key], json!("a model from the list"));
    assert_eq!(
        saved(&state_dir)["auto_review"]["models"]["claude"]["full"]["model"],
        json!("opus")
    );
    set_part(&state_dir, key, &json!(""));
    assert!(saved(&state_dir)["auto_review"]["models"]["claude"]["full"]
        .get("model")
        .is_none());
}

#[test]
fn a_text_of_the_table_is_saved_trimmed_and_empty_clears_it() {
    let state_dir = world("text", &json!({"me": "me"}));
    set_part(&state_dir, "jira_team", &json!("  Our PRs "));
    assert_eq!(saved(&state_dir)["jira_team"], json!("Our PRs"));
    set_part(&state_dir, "jira_team", &json!(" "));
    assert!(saved(&state_dir).get("jira_team").is_none());
}

#[test]
fn a_key_that_is_a_tool_of_the_page_is_not_a_setting_here() {
    let state_dir = world("tool", &json!({"me": "me"}));
    let done = set_part(&state_dir, "tools.phone", &json!("true"));
    assert_eq!(done["errors"]["tools.phone"], json!("not a setting"));
}

#[test]
fn a_jira_status_is_saved_as_the_name_picked_and_no_move_as_its_dash() {
    let state_dir = world("status", &json!({"me": "me"}));
    let key = "tickets.jira_moves.pr.status";
    let done = set_part(&state_dir, key, &json!("Code Review"));
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(
        saved(&state_dir)["tickets"]["jira_moves"]["pr"]["status"],
        json!("Code Review")
    );
    set_part(&state_dir, key, &json!("—"));
    assert_eq!(
        saved(&state_dir)["tickets"]["jira_moves"]["pr"]["status"],
        json!("—")
    );
}

#[test]
fn save_refuses_a_folder_inside_a_repo_and_takes_a_plain_folder() {
    let state_dir = world("ref-folder", &json!({"me": "me"}));
    let inside = state_dir.join("handbook/guides");
    let plain = state_dir.join("team-notes");
    fs::create_dir_all(&inside).unwrap();
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join("onboarding.md"), "start here\n").unwrap();

    let inside_path = inside.clone();
    let mut git = MockGit::new();
    git.expect_prefix().returning(move |folder| {
        if folder == inside_path {
            Ok("guides/".into())
        } else {
            Err(Failed::Said("not a git repository".into()))
        }
    });
    let account = github_answering(|| ());

    let form = |folder: &std::path::Path| {
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "reference_repos": [folder.to_string_lossy()],
        })
    };

    let refused =
        Apply::of(&state_dir).apply_typed(&form(&inside), true, None, Some(&git), Ok(&account));
    let said = refused
        .errors
        .get("reference_repos")
        .map(String::as_str)
        .unwrap_or_default();
    assert!(
        said.contains("not the top of a git repository (it is guides inside one)"),
        "{refused:?}"
    );

    let taken =
        Apply::of(&state_dir).apply_typed(&form(&plain), false, None, Some(&git), Ok(&account));
    assert_eq!(taken.errors.get("reference_repos"), None, "{taken:?}");
    let synced = RefCommits::of(&state_dir, Some(&git)).fetch_now();
    assert_eq!(synced["ok"], json!(true), "{synced}");
    let record: Value =
        serde_json::from_str(&fs::read_to_string(state_dir.join("refs.json")).unwrap()).unwrap();
    let one = record.as_object().unwrap().values().next().unwrap();
    assert_eq!(one["kind"], "docs", "{record}");
    assert_eq!(one["error"], Value::Null, "{record}");
    let _ = fs::remove_dir_all(&*state_dir);
}

#[test]
fn provider_rules_save_as_json_array_and_reject_invalid_rules() {
    let state_dir = world("provider-rules", &json!({"me": "me"}));
    let key = "sessions.provider_rules";
    let sent = r#"[{"repo":"orders","author":"any","session":"review","cli":"agy","model":"gemini-4-neon","effort":"high"}]"#;
    let done = set_part(&state_dir, key, &json!(sent));
    assert_eq!(done["ok"], json!(true), "{done}");
    let kept = &saved(&state_dir)["sessions"]["provider_rules"];
    assert!(kept.is_array(), "{kept}");
    assert!(kept[0].get("repo").is_none(), "{kept}");
    assert!(kept[0].get("author").is_none(), "{kept}");
    let rules = prw_core::cli::providerrule::ProviderRule::list(&prw_core::config::Settings::of(
        &state_dir,
    ));
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].session, "review");
    assert_eq!(rules[0].cli, "agy");

    let as_array = set_part(
        &state_dir,
        key,
        &json!([{"session": "build", "cli": "claude", "model": "", "effort": ""}]),
    );
    assert_eq!(as_array["ok"], json!(true), "{as_array}");
    let rules = prw_core::cli::providerrule::ProviderRule::list(&prw_core::config::Settings::of(
        &state_dir,
    ));
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].session, "build");

    let any_kind = set_part(
        &state_dir,
        key,
        &json!(r#"[{"session":"any","cli":"agy","model":"","effort":""}]"#),
    );
    assert_eq!(any_kind["ok"], json!(false), "{any_kind}");

    let mine_kind = set_part(
        &state_dir,
        key,
        &json!(r#"[{"session":"mine","cli":"agy","model":"","effort":""}]"#),
    );
    assert_eq!(mine_kind["ok"], json!(false), "{mine_kind}");

    let dup = set_part(
        &state_dir,
        key,
        &json!(
            r#"[{"session":"review","cli":"agy","model":"","effort":""},{"session":"Review","cli":"claude","model":"","effort":""}]"#
        ),
    );
    assert_eq!(dup["ok"], json!(false), "{dup}");

    let cleared = set_part(&state_dir, key, &json!("[]"));
    assert_eq!(cleared["ok"], json!(true), "{cleared}");
    assert_eq!(saved(&state_dir)["sessions"]["provider_rules"], json!([]));
}

#[test]
fn setting_a_model_saves_under_its_provider_and_migrates_legacy_once() {
    let state_dir = world(
        "per-provider-migrate",
        &json!({
            "me": "me",
            "sessions": {"cli": "agy"},
            "auto_review": {
                "models": {
                    "full": {"model": "fable", "effort": "max"}
                }
            }
        }),
    );
    let done = set_part(
        &state_dir,
        "auto_review.models.full.model",
        &json!("gemini-4-carbon"),
    );
    assert_eq!(done["ok"], json!(true), "{done}");
    let models = &saved(&state_dir)["auto_review"]["models"];
    assert!(
        models.get("full").is_none(),
        "legacy flat key moved: {models}"
    );
    assert_eq!(
        models["claude"]["full"],
        json!({"model": "fable", "effort": "max"})
    );
    assert_eq!(models["agy"]["full"]["model"], json!("gemini-4-carbon"));

    let wrong = set_part(&state_dir, "auto_review.models.full.model", &json!("opus"));
    assert_eq!(
        wrong["errors"]["auto_review.models.full.model"],
        json!("a model from the list")
    );
}

#[test]
fn legacy_github_host_is_inherited_onto_repos_missing_host() {
    let raw = json!({
        "github_host": "ghe.acme.test",
        "repos": [
            {"repo": "acme/api"},
            {"repo": "acme/pub", "host": "github.com"}
        ]
    });
    let (errors, clean) = crate::validate(&raw, None, None);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(clean["repos"][0]["host"], json!("ghe.acme.test"));
    assert!(clean["repos"][1].get("host").is_none());
    assert!(clean.get("github_host").is_none());

    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .withf(|host| host == "ghe.acme.test" || host == "github.com")
        .returning(|_| Ok("octo".parse().ok()));
    account
        .expect_unreadable()
        .withf(|host, repo| {
            (host == "ghe.acme.test" && repo.as_str() == "acme/api")
                || (host == "github.com" && repo.as_str() == "acme/pub")
        })
        .returning(|_, _| None);
    let (asked, _) = crate::check::asked(&raw, None, Ok(&account));
    assert!(asked.errors.is_empty(), "{:?}", asked.errors);
}

#[test]
fn legacy_top_level_me_is_stripped_on_validate() {
    let raw = json!({
        "me": "old-login",
        "repos": [{"repo": "acme/api"}],
    });
    let (errors, clean) = crate::validate(&raw, None, None);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(clean.get("me").is_none(), "{clean}");
    assert!(clean["repos"][0].get("me").is_none(), "{clean}");
}

#[test]
fn a_key_of_the_file_that_no_setting_knows_stays_when_another_setting_is_saved() {
    let state_dir = world("kept-key", &json!({"me": "me", "made_up_key": ["ABC-12"]}));
    let done = set_part(&state_dir, "auto_fix.on", &json!("true"));
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(saved(&state_dir)["made_up_key"], json!(["ABC-12"]));
}

fn saved_while_other_waits(
    state_dir: &StateDir,
    waiting: (&'static str, Value),
    other: &(&str, Value),
) {
    let (paused, paused_rx) = std::sync::mpsc::sync_channel(1);
    let (go, go_rx) = std::sync::mpsc::sync_channel(1);
    let folder = state_dir.to_path_buf();
    let waiter = std::thread::spawn(move || {
        let state_dir = StateDir::new(folder);
        let _standins = crate::standins::StandIns::both_signed_in();
        crate::file::tests::on_next_lock(move || {
            paused.send(()).unwrap();
            go_rx.recv().unwrap();
        });
        Apply::of(&state_dir).set(waiting.0, &waiting.1, "test: waiting")
    });
    paused_rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .unwrap();
    let done = Apply::of(state_dir).set(other.0, &other.1, "test: other");
    assert_eq!(done["ok"], json!(true), "{done}");
    go.send(()).unwrap();
    let done = waiter.join().unwrap();
    assert_eq!(done["ok"], json!(true), "{done}");
}

#[test]
fn a_text_and_a_usage_key_saved_at_the_same_moment_both_stay_saved() {
    let state_dir = world("race-usage", &json!({"me": "me"}));
    saved_while_other_waits(
        &state_dir,
        ("usage.week", json!("20")),
        &("jira_team", json!("platform")),
    );
    let now = saved(&state_dir);
    assert_eq!(now["usage"]["week"], json!(20), "{now}");
    assert_eq!(now["jira_team"], json!("platform"), "{now}");
}

#[test]
fn a_text_and_a_table_row_saved_at_the_same_moment_both_stay_saved() {
    let state_dir = world("race-part", &json!({"me": "me"}));
    saved_while_other_waits(
        &state_dir,
        ("auto_fix.on", json!("true")),
        &("jira_team", json!("platform")),
    );
    let now = saved(&state_dir);
    assert_eq!(now["auto_fix"]["on"], json!(true), "{now}");
    assert_eq!(now["jira_team"], json!("platform"), "{now}");
}

#[test]
fn two_texts_saved_at_the_same_moment_both_stay_saved() {
    let state_dir = world("race-text", &json!({"me": "me"}));
    saved_while_other_waits(
        &state_dir,
        ("jira_team", json!("platform")),
        &("usage.window", json!("5")),
    );
    let now = saved(&state_dir);
    assert_eq!(now["usage"]["window"], json!(5), "{now}");
    assert_eq!(now["jira_team"], json!("platform"), "{now}");
}

#[test]
fn a_tickets_folder_that_cannot_be_created_is_refused_and_nothing_is_saved() {
    let state_dir = world("tickets-dir-bad", &json!({"me": "me"}));
    let bad = format!("{}/notes", state_dir.config().display());
    let done = set_part(&state_dir, "tickets_dir", &json!(bad));
    assert_eq!(done["ok"], json!(false), "{done}");
    assert_eq!(
        done["errors"]["tickets_dir"],
        json!("cannot be created here")
    );
    assert!(saved(&state_dir).get("tickets_dir").is_none());
}

#[test]
fn a_tickets_folder_that_can_be_created_is_saved() {
    let state_dir = world("tickets-dir-good", &json!({"me": "me"}));
    let home = state_dir.config().parent().unwrap().to_path_buf();
    let good = format!("{}/tickets/new", home.display());
    let done = set_part(&state_dir, "tickets_dir", &json!(good));
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(saved(&state_dir)["tickets_dir"], json!(good));
}

#[test]
fn an_empty_tickets_folder_clears_it() {
    let state_dir = world("tickets-dir-empty", &json!({"me": "me"}));
    let home = state_dir.config().parent().unwrap().to_path_buf();
    let good = format!("{}/tickets", home.display());
    set_part(&state_dir, "tickets_dir", &json!(good));
    assert_eq!(saved(&state_dir)["tickets_dir"], json!(good));
    let done = set_part(&state_dir, "tickets_dir", &json!(" "));
    assert_eq!(done["ok"], json!(true), "{done}");
    assert!(saved(&state_dir).get("tickets_dir").is_none());
}

const HALF_EDIT: &str = "{\"repos\": [";

fn github_during_which_the_file_breaks(state_dir: &StateDir) -> MockGitHost {
    let file = state_dir.config();
    github_answering(move || fs::write(&file, HALF_EDIT).unwrap())
}

#[test]
fn a_file_that_breaks_while_github_checks_the_form_keeps_the_half_edit() {
    let form = json!({"repos": [{"repo": "acme/api"}], "jira_team": "platform"});
    let state_dir = world("breaks-late", &json!({"repos": [{"repo": "acme/api"}]}));
    let account = github_during_which_the_file_breaks(&state_dir);
    let save = || Apply::of(&state_dir).apply_typed(&form, false, None, None, Ok(&account));

    let late = save();
    assert_eq!(
        fs::read_to_string(state_dir.config()).unwrap(),
        HALF_EDIT,
        "{:?}",
        late.errors
    );
    assert!(!late.ok);
    let line = &late.errors["_"];
    assert!(
        line.starts_with("config.json does not parse: line 1")
            && line.ends_with(": Undo last save, or fix it by hand first"),
        "{line}"
    );
    assert_eq!(save().errors, late.errors);
}

#[test]
fn undo_last_save_goes_on_over_a_file_that_breaks_while_github_checks() {
    let form = json!({"repos": [{"repo": "acme/api"}], "jira_team": "platform"});
    let state_dir = world("undo-late", &json!({"repos": [{"repo": "acme/api"}]}));
    let account = github_during_which_the_file_breaks(&state_dir);
    let done = Apply::of(&state_dir).apply_typed(&form, false, Some(UNDO_BY), None, Ok(&account));
    assert!(done.ok, "{:?}", done.errors);
    assert_eq!(saved(&state_dir)["jira_team"], json!("platform"));
}

#[test]
fn a_setting_whose_file_breaks_before_its_write_is_refused_with_the_way_out() {
    let state_dir = world("set-late", &json!({"me": "me"}));
    let file = state_dir.config();
    crate::file::tests::on_next_lock(move || fs::write(file, HALF_EDIT).unwrap());
    let done = set(&state_dir, "jira_team", "platform");
    assert_eq!(done["ok"], json!(false), "{done}");
    let line = done["errors"]["_"].as_str().unwrap();
    assert!(
        line.starts_with("config.json does not parse: line 1")
            && line.ends_with(": Undo last save, or fix it by hand first"),
        "{line}"
    );
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), HALF_EDIT);
}

#[test]
fn executor_saves_validates_clears_and_resets_when_model_leaves_orchestrator() {
    let state_dir = world("executor-row", &json!({"sessions": {"cli": "agy"}}));
    let key = "auto_review.models.building.executor";
    let ok = set_part(&state_dir, key, &json!("gemini-helium"));
    assert_eq!(ok["ok"], json!(true), "{ok}");
    assert_eq!(
        saved(&state_dir)["auto_review"]["models"]["agy"]["building"]["executor"],
        json!("gemini-helium")
    );

    for bad in ["gemini-pro-orchestrator-neon", "bogus"] {
        let err = set_part(&state_dir, key, &json!(bad));
        assert_eq!(err["ok"], json!(false), "{bad}: {err}");
        assert_eq!(
            saved(&state_dir)["auto_review"]["models"]["agy"]["building"]["executor"],
            json!("gemini-helium")
        );
    }

    let cleared = set_part(&state_dir, key, &json!(""));
    assert_eq!(cleared["ok"], json!(true), "{cleared}");
    assert!(
        saved(&state_dir)["auto_review"]["models"]["agy"]["building"]
            .get("executor")
            .is_none()
    );

    set_part(&state_dir, key, &json!("claude-opus-5-5"));
    assert_eq!(
        saved(&state_dir)["auto_review"]["models"]["agy"]["building"]["executor"],
        json!("claude-opus-5-5")
    );
    let switched = set_part(
        &state_dir,
        "auto_review.models.building.model",
        &json!("gemini-4-neon"),
    );
    assert_eq!(switched["ok"], json!(true), "{switched}");
    assert!(
        saved(&state_dir)["auto_review"]["models"]["agy"]["building"]
            .get("executor")
            .is_none(),
        "changing model away from orchestrator clears stale executor"
    );

    let claude_dir = world("executor-claude", &json!({"sessions": {"cli": "claude"}}));
    let refused = set_part(&claude_dir, key, &json!("opus"));
    assert_eq!(refused["ok"], json!(false), "{refused}");
}

#[test]
fn provider_rules_round_trip_with_executor() {
    let state_dir = world("provider-rules-exec", &json!({"me": "me"}));
    let key = "sessions.provider_rules";
    let sent = json!([
        {
            "session": "build",
            "cli": "agy",
            "model": "gemini-pro-orchestrator-neon",
            "effort": "high",
            "executor": "gemini-helium"
        },
        {
            "session": "review",
            "cli": "claude",
            "model": "opus",
            "effort": "high"
        }
    ]);
    let done = set_part(&state_dir, key, &sent);
    assert_eq!(done["ok"], json!(true), "{done}");
    let kept = &saved(&state_dir)["sessions"]["provider_rules"];
    assert_eq!(kept[0]["executor"], json!("gemini-helium"));
    assert!(kept[1].get("executor").is_none());
    let rules = prw_core::cli::providerrule::ProviderRule::list(&prw_core::config::Settings::of(
        &state_dir,
    ));
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].executor, "gemini-helium");
    assert_eq!(rules[1].executor, "");
}

#[test]
fn agy_use_credits_round_trips_through_set_part_and_apply_typed_without_touching_agy_settings() {
    let agy_settings_path = prw_core::cli::Cli::agy_dir().map(|d| d.join("settings.json"));
    let before = agy_settings_path
        .as_ref()
        .and_then(|path| fs::read(path).ok());

    let state_dir = world("agy-use-credits", &json!({"me": "me"}));
    let on = set_part(&state_dir, "sessions.agy_use_credits", &json!("true"));
    assert_eq!(on["ok"], json!(true), "{on}");
    assert_eq!(
        saved(&state_dir)["sessions"]["agy_use_credits"],
        json!(true)
    );

    let off = set_part(&state_dir, "sessions.agy_use_credits", &json!("false"));
    assert_eq!(off["ok"], json!(true), "{off}");
    assert_eq!(
        saved(&state_dir)["sessions"]["agy_use_credits"],
        json!(false)
    );

    let account = github_answering(|| ());
    let form = json!({
        "me": "me",
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "sessions": {"cli": "agy", "usage_fallback": true, "agy_use_credits": true, "provider_rules": []},
    });
    let applied = Apply::of(&state_dir).apply_typed(&form, false, Some("test"), None, Ok(&account));
    assert!(applied.ok, "{applied:?}");
    assert_eq!(
        saved(&state_dir)["sessions"]["agy_use_credits"],
        json!(true)
    );

    let after = agy_settings_path
        .as_ref()
        .and_then(|path| fs::read(path).ok());
    assert_eq!(before, after);
}

#[test]
fn leftover_slack_block_in_config_loads_validates_and_saves_cleanly() {
    let state_dir = world(
        "leftover-slack",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "slack": {"on": true, "channels": ["#eng"], "interval": 300}
        }),
    );
    assert_eq!(
        prw_core::config::Settings::of(&state_dir).watched().len(),
        1
    );
    assert!(
        Apply::of(&state_dir)
            .keep_typed(&saved(&state_dir), "test", None)
            .ok
    );
    assert_eq!(
        Apply::of(&state_dir).set("check_interval", &json!("120"), "test")["ok"],
        json!(true)
    );
    assert_eq!(
        Apply::of(&state_dir).set("slack.on", &json!("true"), "test")["errors"]["slack.on"],
        json!("not a setting")
    );
}
