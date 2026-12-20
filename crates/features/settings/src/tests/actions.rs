use super::Press;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

fn world(name: &str, config: &Value) -> StateDir {
    let folder = std::env::temp_dir().join(format!("prw-addrepo-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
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
    assert_eq!(why.to_string(), "Name it as owner/name.");
    assert_eq!(repos(&state_dir), json!([]));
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
fn add_repo_needs_the_config_the_setup_made() {
    let folder = std::env::temp_dir().join(format!("prw-addrepo-none-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let state_dir = StateDir::new(folder);
    let why = press(&state_dir).add_repo("o/n").unwrap_err();
    assert_eq!(why.to_string(), "no config.json yet: run the setup first");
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
    assert_eq!(said, Ok("Automatic review off for billing".to_string()));
    assert_eq!(
        repos(&state_dir),
        json!([{"repo": "acme/billing", "auto_review": false}])
    );
}

#[test]
fn interval_text_zero_is_manual() {
    assert_eq!(super::interval_text(0), "Manual");
}
