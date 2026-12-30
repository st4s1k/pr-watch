use std::fs;

use prw_core::configlock::ConfigLock;
use prw_core::githost::{MockGitHost, Unread};
use prw_core::reach::Reach;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::ConfigFile;
use prw_types::fresh_dir;

pub(crate) fn on_next_lock(hook: impl FnOnce() + 'static) {
    ConfigLock::on_next_acquire(hook);
}

fn world(name: &str, config: &serde_json::Value) -> StateDir {
    let dir = fresh_dir(&format!("prw-file-{name}"));
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

#[test]
fn me_returns_host_login_when_config_omits_me() {
    let state_dir = world(
        "me-host",
        &json!({
            "repos": [{"repo": "acme/api", "host": "ghe.acme.test"}]
        }),
    );
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "ghe.acme.test")
        .returning(|_| Ok("octo".parse().unwrap()));

    let got = ConfigFile::of(&state_dir)
        .get("me", Some(&account))
        .unwrap();
    assert_eq!(got, "octo\n");
}

#[test]
fn me_falls_back_to_signed_in_host() {
    let state_dir = world(
        "me-fallback",
        &json!({
            "repos": [
                {"repo": "acme/api", "host": "a.acme.test"},
                {"repo": "acme/web", "host": "b.acme.test"}
            ]
        }),
    );
    let mut account = MockGitHost::new();
    account.expect_login().returning(|host| match host {
        "b.acme.test" => Ok("work-octo".parse().unwrap()),
        _ => Err(Unread {
            why: "Not signed in".into(),
            reach: Reach::Answered,
        }),
    });

    let got = ConfigFile::of(&state_dir)
        .get("me", Some(&account))
        .unwrap();
    assert_eq!(got, "work-octo\n");
}

#[test]
fn me_keeps_legacy_config_me_when_present() {
    let state_dir = world("me-legacy", &json!({"me": "legacy-octo"}));
    let got = ConfigFile::of(&state_dir).get("me", None).unwrap();
    assert_eq!(got, "legacy-octo\n");
}

#[test]
fn get_blanks_secret_named_config_keys() {
    let state_dir = world(
        "secret-key",
        &json!({"api_key": "raw-api-key-val", "me": "octo"}),
    );
    let got = ConfigFile::of(&state_dir).get("api_key", None).unwrap();
    assert_eq!(got, "<secret>\n");
    let plain = ConfigFile::of(&state_dir).get("me", None).unwrap();
    assert_eq!(plain, "octo\n");
}

#[test]
fn a_config_that_does_not_parse_is_a_problem_with_or_without_its_backup() {
    let state_dir = world("problem", &json!({"repos": []}));
    assert!(ConfigFile::of(&state_dir).problem().is_none());

    fs::write(
        state_dir.config(),
        "{\"repos\": [\n  {\"repo\": \"acme/api\"\n  {}]}",
    )
    .unwrap();
    let problem = ConfigFile::of(&state_dir).problem().unwrap();
    assert!(problem.text.contains("parse"), "{problem:?}");
    assert!(!problem.has_backup);
    assert_eq!(problem.path, state_dir.config());

    fs::write(state_dir.config().with_extension("json.bak"), "{}").unwrap();
    assert!(ConfigFile::of(&state_dir).problem().unwrap().has_backup);

    fs::write(state_dir.config(), "{}").unwrap();
    assert!(
        ConfigFile::of(&state_dir).problem().is_none(),
        "a fixed file: no bar"
    );
}

#[test]
fn the_stamp_follows_the_bytes_of_the_file_and_not_its_time() {
    let state_dir = world("stamp", &json!({"repos": [{"repo": "acme/orders"}]}));
    let file = ConfigFile::of(&state_dir);
    let first = file.stamp();
    assert_eq!(first, file.stamp());
    let before = fs::metadata(state_dir.config())
        .unwrap()
        .modified()
        .unwrap();
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/search"}]}).to_string(),
    )
    .unwrap();
    fs::File::options()
        .write(true)
        .open(state_dir.config())
        .unwrap()
        .set_modified(before)
        .unwrap();
    assert_ne!(first, file.stamp());
}

#[test]
fn a_missing_file_has_a_stamp_of_its_own() {
    let state_dir = world("stamp-absent", &json!({}));
    let file = ConfigFile::of(&state_dir);
    let present = file.stamp();
    fs::remove_file(state_dir.config()).unwrap();
    let absent = file.stamp();
    assert_ne!(present, absent);
    assert_eq!(absent, ConfigFile::stamp_of(None));
}

#[test]
fn the_answer_carries_the_stamp_of_the_bytes_it_was_read_from() {
    let state_dir = world("stamp-answer", &json!({"repos": [{"repo": "acme/orders"}]}));
    let file = ConfigFile::of(&state_dir);
    let answer = file.answer(None);
    assert_eq!(answer["stamp"], json!(file.stamp()));
    let (stamp, raw) = file.read_stamped();
    assert_eq!(stamp, file.stamp());
    assert_eq!(
        raw.unwrap().unwrap()["repos"][0]["repo"],
        json!("acme/orders")
    );
}

#[test]
fn kept_config_handles_broken_deleted_and_saved_transitions() {
    let state_dir = world("kept-transitions", &json!({"auto_review": {"on": false}}));
    let file = fs::File::options()
        .write(true)
        .open(state_dir.config())
        .unwrap();
    file.set_modified(
        std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000),
    )
    .unwrap();

    let cfg = ConfigFile::of(&state_dir);
    assert_eq!(cfg.read_or_empty()["auto_review"]["on"], false);
    assert_eq!(cfg.read_or_empty()["auto_review"]["on"], false);

    fs::write(state_dir.config(), "{\n  \"repos\": [\n}").unwrap();
    assert_eq!(cfg.read_or_empty(), serde_json::Value::Null);
    let why = cfg.broken().unwrap();
    assert!(why.contains("line 3"), "{why}");

    fs::remove_file(state_dir.config()).unwrap();
    assert!(cfg.read_raw().unwrap().is_none());

    cfg.save(&json!({"auto_review": {"on": true}}), false, "test")
        .unwrap();
    assert_eq!(cfg.read_raw().unwrap().unwrap()["auto_review"]["on"], true);
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn two_threads_changing_different_keys_at_once_keep_both() {
    use std::sync::{Arc, Barrier};
    use std::thread;

    let state_dir = world("concurrent-keys", &json!({}));
    for round in 0..100 {
        let barrier = Arc::new(Barrier::new(2));
        let dir_a = state_dir.clone();
        let dir_b = state_dir.clone();
        let b_a = Arc::clone(&barrier);
        let b_b = Arc::clone(&barrier);
        let t1 = thread::spawn(move || {
            b_a.wait();
            ConfigFile::of(&dir_a)
                .key(&["first_key"], json!(round), "t1")
                .unwrap();
        });
        let t2 = thread::spawn(move || {
            b_b.wait();
            prw_core::config::Settings::put(&dir_b, &["second_key"], json!(round)).unwrap();
        });
        t1.join().unwrap();
        t2.join().unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
        assert_eq!(
            saved["first_key"],
            json!(round),
            "round {round} lost first_key: {saved}"
        );
        assert_eq!(
            saved["second_key"],
            json!(round),
            "round {round} lost second_key: {saved}"
        );
    }
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_form_saved_where_no_file_exists_is_written_whole() {
    let dir = fresh_dir("prw-file-nofile");
    let state_dir = StateDir::new(&dir);
    let form = json!({"me": "ann", "jira_team": "platform"});
    ConfigFile::of(&state_dir)
        .save_merged(None, &form, true, "test")
        .unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved, form);
    let _ = fs::remove_dir_all(&state_dir);
}

fn a_form_saved_over_what_is_no_config_is_refused(name: &str, half_edit: &str) {
    let before = json!({"me": "ann", "repos": [{"repo": "acme/orders"}]});
    let form = json!({"me": "ann", "jira_team": "platform"});
    let state_dir = world(name, &before);
    fs::write(state_dir.config(), half_edit).unwrap();
    let done = ConfigFile::of(&state_dir).save_merged(Some(&before), &form, true, "test");
    assert_eq!(
        fs::read_to_string(state_dir.config()).unwrap(),
        half_edit,
        "{done:?}"
    );
    assert!(done.is_err());
    for copy in ["json.broken", "json.bak"] {
        assert!(!state_dir.config().with_extension(copy).exists(), "{copy}");
    }
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn a_form_saved_over_a_half_edit_is_refused_and_the_edit_stays() {
    a_form_saved_over_what_is_no_config_is_refused("half-edit", "{\"repos\": [");
}

#[test]
fn a_form_saved_over_a_list_is_refused_and_the_list_stays() {
    a_form_saved_over_what_is_no_config_is_refused("list", "[]");
}

#[cfg(unix)]
#[test]
fn save_merged_writes_config_and_backup_with_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = fresh_dir("prw-file-private-perms");
    let state_dir = StateDir::new(root.join("state"));
    let first = json!({"me": "ann", "jira_team": "platform"});
    let second = json!({"me": "ann", "jira_team": "billing"});

    ConfigFile::of(&state_dir)
        .save_merged(None, &first, true, "test")
        .unwrap();
    ConfigFile::of(&state_dir)
        .save_merged(Some(&first), &second, true, "test")
        .unwrap();

    assert_eq!(
        fs::metadata(&*state_dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(state_dir.config())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(state_dir.config().with_extension("json.bak"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let _ = fs::remove_dir_all(&root);
}
