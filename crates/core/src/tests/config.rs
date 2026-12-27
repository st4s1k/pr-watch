use super::{built_repos, reset_built_repos, Settings};
use crate::githost::MergeMethod;
use crate::ConfigError;
use prw_types::fresh_dir;
use prw_types::gitlogin::GitLogin;
use prw_types::reponame::RepoName;
use prw_types::statedir::StateDir;
use serde_json::json;
use std::collections::BTreeSet;

fn names(set: BTreeSet<RepoName>) -> Vec<String> {
    set.into_iter().map(|name| name.to_string()).collect()
}

fn config(all: bool) -> Settings {
    Settings::from(json!({
        "auto_review": {"on": all},
        "repos": [
            {"repo": "acme/orders"},
            {"repo": "acme/billing", "auto_review": false},
            {"repo": "acme/.github", "name": "github", "auto_review": true},
        ],
    }))
}

#[test]
fn a_repo_turned_off_is_not_auto_reviewed_and_all_off_leaves_none() {
    assert_eq!(names(config(true).auto_reviewed()), ["github", "orders"]);
    assert!(config(false).auto_reviewed().is_empty());
}

#[test]
fn a_repo_is_found_by_its_name_or_the_last_part_of_its_address() {
    let settings = config(true);
    let named = |name: &str| name.parse::<RepoName>().unwrap();
    assert!(settings.repo_auto_review(&named("orders")));
    assert!(settings.repo_auto_review(&named("github")));
    assert!(!settings.repo_auto_review(&named("billing")));
    assert!(settings.repo_auto_review(&named("unknown")));
}

#[test]
fn automatic_review_is_on_until_the_config_says_off() {
    assert!(Settings::from(json!({})).auto_review());
    assert!(!Settings::from(json!({"auto_review": {"on": false}})).auto_review());
}

#[test]
fn private_review_is_on_until_the_config_says_off() {
    assert!(Settings::from(json!({})).private_review());
    let off = json!({"auto_review": {"mine": {"on": false}}});
    assert!(!Settings::from(off).private_review());
}

#[test]
fn a_private_review_starts_by_itself_unless_global_auto_or_private_review_is_off() {
    let starts = |config| Settings::from(config).private_review_starts();
    let repo = json!({"repo": "acme/orders"});
    for on in [
        json!({"repos": [repo]}),
        json!({"repos": [{"repo": "acme/orders", "auto_review": false}]}),
        json!({"repos": [{"repo": "acme/orders", "review_level": "none"}]}),
        json!({"repos": [repo], "rules": [{"repo": "orders", "review_level": "none"}]}),
    ] {
        assert!(starts(on.clone()), "{on}");
    }
    for off in [
        json!({"repos": [repo], "auto_review": {"on": false}}),
        json!({"repos": [repo], "auto_review": {"mine": {"on": false}}}),
    ] {
        assert!(!starts(off.clone()), "{off}");
    }
}

#[test]
fn the_merge_method_is_the_one_chosen_and_squash_otherwise() {
    let chosen =
        |method: &str| Settings::from(json!({"auto_merge": {"method": method}})).merge_method();
    assert_eq!(chosen("merge"), MergeMethod::Merge);
    assert_eq!(chosen("rebase"), MergeMethod::Rebase);
    assert_eq!(chosen("octopus"), MergeMethod::Squash);
    assert_eq!(
        Settings::from(json!({})).merge_method(),
        MergeMethod::Squash
    );
}

#[test]
fn a_repos_environments_come_in_order_and_one_with_a_problem_is_left_out() {
    let good = |name: &str| json!({"name": name, "repo": "acme/deploys", "file": format!("{name}.yaml"), "pattern": "tag: (\\S+)"});
    let settings = Settings::from(json!({"repos": [
        {"repo": "acme/shop", "environments": [good("dev"), {"name": "bad", "repo": "acme/deploys", "file": "x", "pattern": "no capture"}, good("stage")]},
        {"repo": "acme/other"},
    ]}));
    let names = |repo: &str| environment_names(&settings, &repo.parse().unwrap());
    assert_eq!(names("shop"), ["dev", "stage"]);
    assert_eq!(names("other"), Vec::<String>::new());
}

#[test]
fn watched_ignores_top_level_me_and_resolves_login_per_host() {
    let settings = Settings::from(json!({
        "me": "old-login",
        "repos": [
            {"repo": "acme/api"},
            {"repo": "corp/web", "host": "ghe.acme.test"},
            {"repo": "acme/pinned", "me": "pinned"},
        ],
    }));
    let watched = settings.watched();
    assert_eq!(watched[0].me, None);
    assert_eq!(watched[1].me, None);
    assert_eq!(watched[2].me.as_ref().map(GitLogin::as_str), Some("pinned"));

    let mut account = crate::githost::MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .returning(|_| Ok("new-login".parse().unwrap()));
    account
        .expect_login()
        .withf(|host| host == "ghe.acme.test")
        .returning(|_| Ok("corp-login".parse().unwrap()));

    let resolved = settings.watched_with_logins(Some(&account));
    assert_eq!(
        resolved[0].me.as_ref().map(GitLogin::as_str),
        Some("new-login")
    );
    assert_eq!(
        resolved[1].me.as_ref().map(GitLogin::as_str),
        Some("corp-login")
    );
    assert_eq!(
        resolved[2].me.as_ref().map(GitLogin::as_str),
        Some("pinned")
    );
    assert_eq!(crate::login::Wrong::check(&account, &resolved[0]), Ok(()));
    assert_eq!(crate::login::Wrong::check(&account, &resolved[1]), Ok(()));
}

#[test]
fn a_repo_looked_up_by_name_is_the_first_one_the_list_has_under_it() {
    let settings = Settings::from(json!({
        "github_host": "ghe.acme.test",
        "repos": [
            {"repo": "not a slug", "name": "api"},
            {"repo": "not a slug", "name": "lost"},
            {"repo": "acme/first", "name": "api", "folder": "/work/first"},
            {"repo": "acme/second", "name": "api", "folder": "/work/second"},
            {"repo": "acme/unnamed"},
            {"repo": "acme/misnamed", "name": "not a name"},
            {"repo": "corp/web", "name": "web", "host": "github.com"},
            {"repo": "acme/pinned", "name": "pinned", "me": "pinned"},
        ],
    }));
    for name in [
        "api", "lost", "first", "unnamed", "misnamed", "web", "pinned", "unknown",
    ] {
        let name: RepoName = name.parse().unwrap();
        let listed = settings
            .watched()
            .into_iter()
            .find(|repo| repo.name == name);
        assert_eq!(
            format!("{:?}", settings.repo(&name)),
            format!("{listed:?}"),
            "{name}"
        );
    }
}

fn filled(mut entry: serde_json::Value) -> serde_json::Value {
    entry["auto_review"] = json!(false);
    entry["review_level"] = json!("none");
    entry["reviewer_group"] = json!("payments");
    entry["environments"] = json!([
        {"name": "dev", "repo": "acme/deploys", "file": "dev.yaml", "pattern": "tag: (\\S+)"},
    ]);
    entry["auto_rebase"] = json!({"check": "make check"});
    entry
}

fn with_repos(repos: &serde_json::Value) -> Settings {
    Settings::from(json!({"groups": {"payments": ["ann", "bob"]}, "repos": repos}))
}

fn acme_named_api_beside_corp() -> Settings {
    with_repos(&json!([
        filled(json!({"repo": "acme/orders", "name": "api"})),
        {"repo": "corp/orders"},
    ]))
}

fn environment_names(settings: &Settings, repo: &RepoName) -> Vec<String> {
    let environments = settings.environments(repo);
    environments.into_iter().map(|one| one.name).collect()
}

fn assert_has_the_filled_values(settings: &Settings, name: &str) {
    let name: RepoName = name.parse().unwrap();
    assert!(!settings.repo_auto_review(&name));
    assert!(settings.repo_review_none(&name));
    assert!(!settings.repo_review_on(&name));
    let logins = vec!["ann".to_string(), "bob".to_string()];
    let group = Some(("payments".to_string(), logins));
    assert_eq!(settings.reviewer_group(&name), group);
    assert_eq!(environment_names(settings, &name), ["dev"]);
    assert_eq!(settings.rebase_check(&name), "make check");
}

#[test]
fn a_repo_with_a_name_of_its_own_keeps_its_auto_review_from_a_repo_whose_real_name_is_the_same() {
    let settings = acme_named_api_beside_corp();
    assert!(settings.repo_auto_review(&"orders".parse().unwrap()));
}

#[test]
fn a_repo_with_a_name_of_its_own_keeps_not_reviewed_from_a_repo_whose_real_name_is_the_same() {
    let settings = acme_named_api_beside_corp();
    let orders: RepoName = "orders".parse().unwrap();
    assert!(!settings.repo_review_none(&orders));
    assert!(settings.repo_review_on(&orders));
}

#[test]
fn a_repo_with_a_name_of_its_own_keeps_its_reviewers_from_a_repo_whose_real_name_is_the_same() {
    let settings = acme_named_api_beside_corp();
    let orders: RepoName = "orders".parse().unwrap();
    assert_eq!(settings.reviewer_group(&orders), None);
    assert!(!settings.own_reviewer_group(&orders));
}

#[test]
fn a_repo_with_a_name_of_its_own_keeps_its_environments_from_a_repo_whose_real_name_is_the_same() {
    let settings = acme_named_api_beside_corp();
    let environments = environment_names(&settings, &"orders".parse().unwrap());
    assert_eq!(environments, Vec::<String>::new());
}

#[test]
fn a_repo_with_a_name_of_its_own_keeps_its_rebase_check_from_a_repo_whose_real_name_is_the_same() {
    let settings = acme_named_api_beside_corp();
    assert_eq!(settings.rebase_check(&"orders".parse().unwrap()), "");
}

#[test]
fn a_repo_with_a_name_of_its_own_has_its_settings_under_that_name() {
    assert_has_the_filled_values(&acme_named_api_beside_corp(), "api");
}

#[test]
fn a_repo_with_no_name_of_its_own_has_its_settings_under_its_real_name() {
    let settings = with_repos(&json!([filled(json!({"repo": "acme/orders"}))]));
    assert_has_the_filled_values(&settings, "orders");
}

#[test]
fn looking_up_one_repo_builds_that_repo_alone() {
    let settings = Settings::from(json!({"repos": [
        {"repo": "acme/one"},
        {"repo": "acme/two"},
        {"repo": "acme/three"},
        {"repo": "acme/four"},
        {"repo": "acme/five"},
    ]}));
    let built = |name: &str| {
        reset_built_repos();
        let _ = settings.repo(&name.parse().unwrap());
        built_repos()
    };
    assert_eq!([built("one"), built("five"), built("unknown")], [1, 1, 0]);
}

fn scratch_state(name: &str) -> StateDir {
    let dir = fresh_dir(&format!("prw-config-{name}"));
    StateDir::new(dir)
}

#[test]
fn a_press_that_saves_does_not_write_over_a_config_that_does_not_parse() {
    let state = scratch_state("put-invalid");
    std::fs::write(state.config(), r#"{"repos": [{"repo": "acme/or"#).unwrap();

    let result = Settings::put(&state, &["auto_review", "on"], json!(false));

    assert!(matches!(result, Err(ConfigError::NotRead { .. })));
    assert_eq!(
        std::fs::read(state.config()).unwrap(),
        br#"{"repos": [{"repo": "acme/or"#
    );
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_press_that_saves_does_not_write_over_a_config_that_is_not_an_object() {
    let state = scratch_state("put-array");
    std::fs::write(state.config(), "[1]").unwrap();

    assert!(Settings::put(&state, &["auto_review", "on"], json!(false)).is_err());

    assert_eq!(std::fs::read(state.config()).unwrap(), b"[1]");
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_press_that_saves_makes_the_config_when_there_is_none() {
    let state = scratch_state("put-missing");

    Settings::put(&state, &["auto_review", "on"], json!(false)).unwrap();

    assert!(!Settings::of(&state).auto_review());
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[cfg(unix)]
#[test]
fn a_press_that_saves_the_value_already_saved_leaves_the_file_alone() {
    use std::os::unix::fs::MetadataExt;
    let state = scratch_state("put-same");
    std::fs::write(state.config(), r#"{"auto_review": {"on": false}}"#).unwrap();
    let before = std::fs::metadata(state.config()).unwrap();

    Settings::put(&state, &["auto_review", "on"], json!(false)).unwrap();

    let after = std::fs::metadata(state.config()).unwrap();
    assert_eq!(after.ino(), before.ino());
    assert_eq!(after.modified().unwrap(), before.modified().unwrap());
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_press_that_saves_a_new_value_or_under_a_missing_parent_writes_the_file() {
    let state = scratch_state("put-changed");
    std::fs::write(state.config(), r#"{"auto_review": {"on": false}}"#).unwrap();

    Settings::put(&state, &["auto_review", "on"], json!(true)).unwrap();
    assert!(Settings::of(&state).auto_review());

    std::fs::write(state.config(), r#"{"auto_review": 5}"#).unwrap();
    Settings::put(&state, &["auto_review", "on"], json!(false)).unwrap();
    assert!(!Settings::of(&state).auto_review());
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_config_that_does_not_parse_gives_its_backup_at_start() {
    let state = scratch_state("bak-good");
    std::fs::write(state.config(), "{broken").unwrap();
    std::fs::write(
        state.config().with_extension("json.bak"),
        r#"{"auto_review": {"on": false}}"#,
    )
    .unwrap();

    assert!(!Settings::of(&state).auto_review());
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_config_that_does_not_parse_and_has_no_backup_gives_the_defaults() {
    let state = scratch_state("bak-none");
    std::fs::write(state.config(), "{broken").unwrap();

    assert!(Settings::of(&state).auto_review());
    assert_eq!(std::fs::read(state.config()).unwrap(), b"{broken");
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn put_after_a_kept_value_is_seen_on_the_next_read_and_keeps_other_keys() {
    let state = scratch_state("put-after-kept");
    let mut file = std::fs::File::create(state.config()).unwrap();
    std::io::Write::write_all(
        &mut file,
        br#"{"auto_review": {"on": true}, "auto_merge": {"method": "rebase"}}"#,
    )
    .unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
        .unwrap();

    assert!(Settings::of(&state).auto_review());
    Settings::put(&state, &["auto_review", "on"], json!(false)).unwrap();

    let next = Settings::of(&state);
    assert!(!next.auto_review());
    assert_eq!(next.merge_method(), MergeMethod::Rebase);
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_kept_good_config_is_still_remembered_when_the_file_breaks() {
    let state = scratch_state("kept-then-broken");
    let mut file = std::fs::File::create(state.config()).unwrap();
    std::io::Write::write_all(&mut file, br#"{"auto_review": {"on": false}}"#).unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
        .unwrap();

    let _ = crate::configkept::ConfigKept::read(&state).unwrap();
    assert!(!Settings::of(&state).auto_review());

    std::fs::write(state.config(), "{broken").unwrap();
    assert!(!Settings::of(&state).auto_review());
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn deleting_the_config_forgets_the_last_good_one_before_a_broken_file() {
    let state = scratch_state("delete-forgets");
    std::fs::write(state.config(), r#"{"auto_review": {"on": false}}"#).unwrap();
    assert!(!Settings::of(&state).auto_review());

    std::fs::remove_file(state.config()).unwrap();
    assert!(Settings::of(&state).auto_review());

    std::fs::write(state.config(), "{broken").unwrap();
    assert!(Settings::of(&state).auto_review());
    let _ = std::fs::remove_dir_all(state.config().parent().unwrap());
}

#[test]
fn a_notification_is_sent_only_with_the_switch_on_and_inside_the_hours() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let noon = prw_types::clock::parse("2026-11-04T12:00:00Z").unwrap();
    let night = prw_types::clock::parse("2026-11-04T22:00:00Z").unwrap();
    let settings = |on: bool| {
        Settings::from(json!({
            "notifications": on,
            "working_hours": {"on": true, "from": "09:00", "to": "17:00"},
        }))
    };
    assert!(settings(true).tells_at(noon));
    assert!(!settings(true).tells_at(night));
    assert!(!settings(false).tells_at(noon));
    assert!(!settings(false).tells_at(night));
}

#[test]
fn the_time_between_checks_follows_the_hours_with_its_defaults_and_least_values() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let noon = prw_types::clock::parse("2026-11-04T12:00:00Z").unwrap();
    let night = prw_types::clock::parse("2026-11-04T22:00:00Z").unwrap();
    let on = json!({"on": true, "from": "09:00", "to": "17:00"});
    let off = json!({"on": false, "from": "09:00", "to": "17:00"});
    for (config, inside, outside) in [
        (json!({"working_hours": on}), 60, 3600),
        (
            json!({"working_hours": on, "check_interval": 5, "after_hours_interval": 5}),
            30,
            60,
        ),
        (
            json!({"working_hours": on, "check_interval": 0, "after_hours_interval": 0}),
            0,
            0,
        ),
        (
            json!({"working_hours": on, "check_interval": 1800, "after_hours_interval": 7200}),
            1800,
            7200,
        ),
        (
            json!({"working_hours": off, "check_interval": 1800, "after_hours_interval": 7200}),
            1800,
            1800,
        ),
    ] {
        let settings = Settings::from(config.clone());
        assert_eq!(settings.check_every(noon), inside, "at noon: {config}");
        assert_eq!(settings.check_every(night), outside, "at night: {config}");
    }
}

#[test]
fn reviews_start_by_themselves_with_the_switch_on_or_a_rule_that_starts_them() {
    let rule = |level: &str| json!([{"author": "lena", "review_level": level}]);
    let private = json!({"on": true});
    for (on, mine, rules, starts) in [
        (true, json!({}), json!(null), true),
        (true, json!({}), rule("none"), true),
        (false, json!({}), rule("full"), true),
        (false, json!({}), rule("comments"), true),
        (false, json!({}), rule("ask"), false),
        (false, json!({}), rule("none"), false),
        (
            false,
            json!({}),
            json!([{"repo": "orders", "review_level": "full"}]),
            true,
        ),
        (
            false,
            json!({}),
            json!([{"group": "core", "review_level": "full"}]),
            true,
        ),
        (false, json!({}), json!([{"review_level": "full"}]), false),
        (
            false,
            json!({}),
            json!([{"author": " ", "review_level": "full"}]),
            false,
        ),
        (
            false,
            json!({}),
            json!([{"author": "lena", "auto_approve": true}]),
            false,
        ),
        (false, json!({}), json!([]), false),
        (false, json!({}), json!(null), false),
        (false, private, json!(null), false),
    ] {
        let config = json!({"auto_review": {"on": on, "mine": mine}, "rules": rules});
        assert_eq!(
            Settings::from(config.clone()).reviews_start_by_themselves(),
            starts,
            "{config}"
        );
    }
}

#[test]
fn autonomous_write_flags_default_to_false_and_respect_explicit_true() {
    let empty = Settings::from(json!({}));
    assert!(!empty.auto_fix());
    assert!(!empty.auto_push());
    assert!(!empty.post_every_reply());
    assert!(!empty.solve_conflicts());
    assert!(!empty.ask_reviewers());
    assert!(!empty.ask_again());

    let enabled = Settings::from(json!({
        "auto_fix": {"on": true},
        "auto_push": {"on": true},
        "post_every_reply": {"on": true},
        "solve_conflicts": {"on": true},
        "ask_again": {"on": true},
        "tickets": {"ask_reviewers": true},
    }));
    assert!(enabled.auto_fix());
    assert!(enabled.auto_push());
    assert!(enabled.post_every_reply());
    assert!(enabled.solve_conflicts());
    assert!(enabled.ask_reviewers());
    assert!(enabled.ask_again());
}
