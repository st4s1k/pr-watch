use super::Press;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn world(name: &str, config: &Value) -> StateDir {
    let folder = fresh_dir(&format!("prw-addrepo-{name}"));
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn repos(state_dir: &StateDir) -> Value {
    let saved: Value = serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap())
        .expect("config.json reads");
    saved["repos"].clone()
}

fn press(state_dir: &StateDir) -> Press<'_> {
    Press {
        state_dir,
        by: "test: add repo".into(),
    }
}

#[test]
fn add_repo_watches_it_with_the_defaults() {
    let state_dir = world("defaults", &json!({"repos": [{"repo": "o/old"}]}));
    let said = press(&state_dir).add_repo("o/n").unwrap();
    assert_eq!(said, "o/n added");
    assert_eq!(
        repos(&state_dir),
        json!([{"repo": "o/old"}, {"repo": "o/n"}])
    );
}

#[test]
fn add_repo_twice_adds_it_once() {
    let state_dir = world("twice", &json!({"repos": [{"repo": "o/old"}]}));
    press(&state_dir).add_repo("o/n").unwrap();
    let said = press(&state_dir).add_repo("O/N").unwrap();
    assert_eq!(said, "O/N is watched already");
    assert_eq!(
        repos(&state_dir),
        json!([{"repo": "o/old"}, {"repo": "o/n"}])
    );
}

#[test]
fn add_repo_refuses_a_name_without_an_owner() {
    let state_dir = world("owner", &json!({"repos": []}));
    let why = press(&state_dir).add_repo("just-a-name").unwrap_err();
    assert_eq!(why.to_string(), "Name it as owner/name or host/owner/name.");
    assert_eq!(repos(&state_dir), json!([]));
}

#[test]
fn add_repo_accepts_a_host_before_owner_and_name() {
    let state_dir = StateDir::new(fresh_dir("prw-addrepo-ghe"));
    let said = press(&state_dir)
        .add_repo("ghe.example.com/acme/api")
        .unwrap();
    assert_eq!(said, "ghe.example.com/acme/api added");
    assert_eq!(
        repos(&state_dir),
        json!([{"repo": "acme/api", "host": "ghe.example.com"}])
    );
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(
        prw_core::config::Settings::from(saved).hosts(),
        vec!["ghe.example.com".to_string()]
    );

    let again = press(&state_dir)
        .add_repo("GHE.EXAMPLE.COM/ACME/API")
        .unwrap();
    assert_eq!(again, "GHE.EXAMPLE.COM/ACME/API is watched already");

    press(&state_dir).add_repo("github.com/o/n").unwrap();
    assert_eq!(
        repos(&state_dir),
        json!([
            {"repo": "acme/api", "host": "ghe.example.com"},
            {"repo": "o/n"}
        ])
    );

    press(&state_dir).add_repo("notahost/o/n").unwrap_err();
    press(&state_dir).add_repo("bad host/o/n").unwrap_err();
}

#[test]
fn add_repo_refuses_a_short_name_another_repo_holds() {
    let state_dir = world("taken", &json!({"repos": [{"repo": "o/api"}]}));
    let why = press(&state_dir).add_repo("other/api").unwrap_err();
    assert!(
        why.to_string().contains("short name must be unique"),
        "{why}"
    );
    assert_eq!(repos(&state_dir), json!([{"repo": "o/api"}]));
}

#[test]
fn first_presses_make_the_config_when_there_is_none() {
    let state_dir = StateDir::new(fresh_dir("prw-addrepo-none"));
    let press = press(&state_dir);
    press.add_repo("o/n").unwrap();
    press.interval(false, Some(300)).unwrap();
    press.hours("08:00", "17:00", Some(true)).unwrap();
    press.whats_new(Some(false)).unwrap();
    let saved: Value =
        serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["repos"], json!([{"repo": "o/n"}]));
    assert_eq!(saved["check_interval"], json!(300));
    assert_eq!(saved["working_hours"]["on"], json!(true));
    assert_eq!(saved["update_show_whats_new"], json!(false));
}

#[test]
fn a_press_keeps_a_config_that_does_not_parse() {
    let state_dir = StateDir::new(fresh_dir("prw-addrepo-broken"));
    fs::write(state_dir.config(), "{not json").unwrap();
    press(&state_dir).add_repo("o/n").unwrap_err();
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), "{not json");
}

#[test]
fn add_repo_gives_a_dotted_short_name_one_that_fits() {
    let state_dir = world("dotted", &json!({"repos": []}));
    press(&state_dir).add_repo("acme/.github").unwrap();
    press(&state_dir).add_repo("acme/docs.site").unwrap();
    assert_eq!(
        repos(&state_dir),
        json!([
            {"repo": "acme/.github", "name": "github"},
            {"repo": "acme/docs.site", "name": "docs-site"},
        ])
    );
}

#[test]
fn add_repo_says_a_clash_when_the_fitting_name_is_taken() {
    let state_dir = world("dotted-taken", &json!({"repos": [{"repo": "o/github"}]}));
    let why = press(&state_dir).add_repo("acme/.github").unwrap_err();
    assert!(
        why.to_string().contains("short name must be unique"),
        "{why}"
    );
    assert_eq!(repos(&state_dir), json!([{"repo": "o/github"}]));
}

#[test]
fn a_repo_switch_finds_the_repo_by_the_short_name_it_shows() {
    let state_dir = world("flip-short", &json!({"repos": [{"repo": "acme/billing"}]}));
    let switch = crate::switches::Switch::find("auto-review").unwrap();
    let said = press(&state_dir)
        .flip(switch, false, Some("billing"))
        .map_err(|why| why.to_string());
    assert_eq!(said, Ok("Auto review off for billing".to_string()));
    assert_eq!(
        repos(&state_dir),
        json!([{"repo": "acme/billing", "auto_review": false}])
    );
}

#[test]
fn interval_text_zero_is_manual() {
    assert_eq!(super::interval_text(0), "Manual");
}

#[test]
fn hours_off_keeps_a_window_saved_while_the_press_was_on_its_way() {
    let state_dir = world(
        "hours-race",
        &json!({"working_hours": {"on": true, "from": "08:00", "to": "19:00"}}),
    );
    let config = state_dir.config();
    prw_core::configlock::ConfigLock::on_next_acquire(move || {
        let newer = json!({"working_hours": {"on": true, "from": "09:00", "to": "17:00"}});
        fs::write(&config, newer.to_string()).unwrap();
    });
    let said = press(&state_dir).put_hours("", "", Some(false)).unwrap();
    assert_eq!(said, "Working hours off: it works at any hour");
    let saved: Value = serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap())
        .expect("config.json reads");
    assert_eq!(
        saved["working_hours"],
        json!({"on": false, "from": "09:00", "to": "17:00"})
    );
}

#[test]
fn hours_with_a_bad_time_write_nothing() {
    let state_dir = world(
        "hours-bad",
        &json!({"working_hours": {"on": true, "from": "08:00", "to": "19:00"}}),
    );
    let before = fs::read(state_dir.config()).unwrap();
    let why = press(&state_dir).put_hours("25:99", "", None).unwrap_err();
    assert_eq!(why.to_string(), "a time of day, 24 h (HH:MM, e.g. 08:00)");
    assert_eq!(fs::read(state_dir.config()).unwrap(), before);
}
