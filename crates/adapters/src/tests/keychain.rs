use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use prw_core::process::Failed;
use prw_core::tokens::TokenPlace;
use serde_json::json;

use super::store::SecretStore;
use super::{Keychain, TokenStore};

#[test]
fn a_saved_token_never_shows_in_argv() {
    let s = testkit::Sandbox::answering(&json!([]));

    Keychain::put("ghe.example.com", "s3cret-token").expect("saved");

    assert_eq!(
        Keychain::get("ghe.example.com").unwrap().as_deref(),
        Some("s3cret-token")
    );
    let calls = s.security_calls();
    assert_eq!(calls[0], ["-i"]);
    for call in calls {
        assert!(!call.join(" ").contains("s3cret-token"), "{call:?}");
    }
    assert!(s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
}

#[test]
fn a_host_without_an_item_has_no_token() {
    let _s = testkit::Sandbox::answering(&json!([]));

    assert_eq!(Keychain::get("nowhere.example.com").unwrap(), None);
}

#[test]
fn an_empty_host_is_github_com() {
    let _s = testkit::Sandbox::answering(&json!([]));

    assert_eq!(Keychain::get("").unwrap().as_deref(), Some(testkit::TOKEN));
}

fn reads(s: &testkit::Sandbox) -> usize {
    s.security_calls()
        .iter()
        .filter(|call| {
            call.first()
                .is_some_and(|word| word == "find-generic-password")
        })
        .count()
}

#[test]
fn ten_gets_of_one_host_inside_a_minute_start_the_program_once() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");

    for _ in 0..10 {
        assert_eq!(
            Keychain::get("github.com").unwrap().as_deref(),
            Some(testkit::TOKEN)
        );
    }

    assert_eq!(reads(&s), 1);
}

#[test]
fn a_get_after_a_put_gives_the_new_token_without_a_read() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    assert_eq!(
        Keychain::get("github.com").unwrap().as_deref(),
        Some(testkit::TOKEN)
    );

    Keychain::put("github.com", "made-up-new-token").expect("saved");
    let after_put = reads(&s);
    assert_eq!(after_put, 2);

    assert_eq!(
        Keychain::get("github.com").unwrap().as_deref(),
        Some("made-up-new-token")
    );
    assert_eq!(reads(&s), after_put);
}

#[test]
fn a_copy_older_than_a_minute_is_read_again() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    assert_eq!(
        Keychain::get("github.com").unwrap().as_deref(),
        Some(testkit::TOKEN)
    );
    s.github_token("github.com", Some("made-up-rotated-token"));

    std::env::set_var("PRW_NOW", "2026-12-19T10:00:59Z");
    assert_eq!(
        Keychain::get("github.com").unwrap().as_deref(),
        Some(testkit::TOKEN)
    );
    std::env::set_var("PRW_NOW", "2026-12-19T10:01:00Z");
    assert_eq!(
        Keychain::get("github.com").unwrap().as_deref(),
        Some("made-up-rotated-token")
    );

    assert_eq!(reads(&s), 2);
}

#[test]
fn two_hosts_keep_two_copies() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    s.github_token("ghe.example.com", Some("made-up-ghe-token"));

    for _ in 0..3 {
        assert_eq!(
            Keychain::get("github.com").unwrap().as_deref(),
            Some(testkit::TOKEN)
        );
        assert_eq!(
            Keychain::get("ghe.example.com").unwrap().as_deref(),
            Some("made-up-ghe-token")
        );
    }

    assert_eq!(reads(&s), 2);
}

#[test]
fn a_missing_token_is_asked_again_next_time() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");

    assert_eq!(Keychain::get("late.example.com").unwrap(), None);
    s.github_token("late.example.com", Some("made-up-late-token"));

    assert_eq!(
        Keychain::get("late.example.com").unwrap().as_deref(),
        Some("made-up-late-token")
    );
    assert_eq!(reads(&s), 2);
}

#[test]
fn forget_deletes_the_item_and_clears_its_cached_copy() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    Keychain::put("ghe.example.com", "s3cret-token").expect("saved");
    assert_eq!(
        Keychain::get("ghe.example.com").unwrap().as_deref(),
        Some("s3cret-token")
    );

    Keychain::forget("ghe.example.com").expect("forgot");

    let deletes: Vec<Vec<String>> = s
        .security_calls()
        .into_iter()
        .filter(|call| call.first().is_some_and(|w| w == "delete-generic-password"))
        .collect();
    assert_eq!(
        deletes,
        vec![vec![
            "delete-generic-password".to_string(),
            "-s".into(),
            "pr-watch-github".into(),
            "-a".into(),
            "ghe.example.com".into(),
        ]]
    );
    assert!(!s
        .github_tokens()
        .contains_key("pr-watch-github/ghe.example.com"));
    assert_eq!(Keychain::get("ghe.example.com").unwrap(), None);
}

#[test]
fn forget_of_a_missing_item_succeeds() {
    let s = testkit::Sandbox::answering(&json!([]));

    let result = Keychain::forget("absent.example.com");

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        s.security_calls(),
        vec![vec![
            "delete-generic-password".to_string(),
            "-s".into(),
            "pr-watch-github".into(),
            "-a".into(),
            "absent.example.com".into(),
        ]]
    );
    assert_eq!(Keychain::get("absent.example.com").unwrap(), None);
}

#[test]
fn forget_reports_a_keychain_error() {
    let _s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("FAKE_SECURITY_FAIL", "keychain locked");
    let result = Keychain::forget("github.com");
    std::env::remove_var("FAKE_SECURITY_FAIL");

    let err = result.expect_err("error must not be hidden");
    assert!(err.to_string().contains("keychain locked"), "{err}");
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StoreKey {
    service: String,
    account: String,
}

enum StoreRule {
    Working,
    FailAll(&'static str),
    FailPut(&'static str),
    DropOnPut,
    WrongReadBack(&'static str),
}

struct FakeSecretStore {
    rule: Mutex<StoreRule>,
    items: Mutex<HashMap<StoreKey, String>>,
    calls: Mutex<Vec<String>>,
    reads: AtomicUsize,
}

impl FakeSecretStore {
    fn new(rule: StoreRule) -> Self {
        Self {
            rule: Mutex::new(rule),
            items: Mutex::new(HashMap::new()),
            calls: Mutex::new(Vec::new()),
            reads: AtomicUsize::new(0),
        }
    }

    fn key(service: &str, account: &str) -> StoreKey {
        StoreKey {
            service: service.into(),
            account: account.into(),
        }
    }

    fn seed(&self, service: &str, account: &str, value: &str) {
        self.items
            .lock()
            .unwrap()
            .insert(Self::key(service, account), value.into());
    }

    fn set_rule(&self, rule: StoreRule) {
        *self.rule.lock().unwrap() = rule;
    }

    fn read_count(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    fn call_log(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn stored(&self, service: &str, account: &str) -> Option<String> {
        self.items
            .lock()
            .unwrap()
            .get(&Self::key(service, account))
            .cloned()
    }
}

impl SecretStore for FakeSecretStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, Failed> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.calls
            .lock()
            .unwrap()
            .push(format!("get:{service}/{account}"));
        match *self.rule.lock().unwrap() {
            StoreRule::Working | StoreRule::FailPut(_) => Ok(self
                .items
                .lock()
                .unwrap()
                .get(&Self::key(service, account))
                .cloned()),
            StoreRule::FailAll(why) => Err(Failed::Said(why.into())),
            StoreRule::DropOnPut => Ok(None),
            StoreRule::WrongReadBack(wrong) => Ok(Some(wrong.into())),
        }
    }

    fn put(&self, service: &str, account: &str, value: &str) -> Result<(), Failed> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("put:{service}/{account}"));
        match *self.rule.lock().unwrap() {
            StoreRule::Working => {
                self.items
                    .lock()
                    .unwrap()
                    .insert(Self::key(service, account), value.into());
                Ok(())
            }
            StoreRule::FailAll(why) | StoreRule::FailPut(why) => Err(Failed::Said(why.into())),
            StoreRule::DropOnPut | StoreRule::WrongReadBack(_) => Ok(()),
        }
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), Failed> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("delete:{service}/{account}"));
        match *self.rule.lock().unwrap() {
            StoreRule::Working | StoreRule::DropOnPut | StoreRule::WrongReadBack(_) => {
                self.items
                    .lock()
                    .unwrap()
                    .remove(&Self::key(service, account));
                Ok(())
            }
            StoreRule::FailAll(why) | StoreRule::FailPut(why) => Err(Failed::Said(why.into())),
        }
    }
}

fn temp_tokens_dir(name: &str) -> PathBuf {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "prw-keychain-{name}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("tokens")
}

#[test]
fn missing_or_locked_store_falls_back_to_private_file_and_reads_back() {
    for why in [
        "No default store has been set",
        "keychain locked",
        "secret service failed",
    ] {
        let dir = temp_tokens_dir("fallback");
        let store = TokenStore::with_local_cache(
            FakeSecretStore::new(StoreRule::FailAll(why)),
            Some(dir.clone()),
        );

        let place = store
            .put_item(
                "pr-watch-github",
                "github.com",
                "github.com",
                "tok-fallback",
            )
            .expect("private file succeeds");

        assert_eq!(place, TokenPlace::File, "{why}");
        let kept = store
            .get_item("pr-watch-github", "github.com", "github.com")
            .unwrap()
            .expect("token readable from file");
        assert_eq!(kept.value, "tok-fallback");
        assert_eq!(kept.place, TokenPlace::File);
        assert_eq!(
            store.place_of("pr-watch-github", "github.com", "github.com"),
            TokenPlace::File
        );
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}

#[test]
fn store_that_drops_or_changes_on_read_back_falls_back_to_private_file() {
    for rule in [
        StoreRule::DropOnPut,
        StoreRule::WrongReadBack("wrong-value"),
    ] {
        let dir = temp_tokens_dir("readback");
        let store = TokenStore::with_local_cache(FakeSecretStore::new(rule), Some(dir.clone()));

        let place = store
            .put_item(
                "pr-watch-github",
                "ghe.example.com",
                "ghe.example.com",
                "tok-expected",
            )
            .expect("private file succeeds");

        assert_eq!(place, TokenPlace::File);
        assert!(dir.join("ghe.example.com").is_file());
        let kept = store
            .get_item("pr-watch-github", "ghe.example.com", "ghe.example.com")
            .unwrap()
            .expect("token readable from file");
        assert_eq!(kept.value, "tok-expected");
        assert_eq!(kept.place, TokenPlace::File);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}

#[test]
fn working_store_keeps_no_private_file_and_drops_an_existing_one() {
    let dir = temp_tokens_dir("working-store");
    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("locked")),
        Some(dir.clone()),
    );
    assert_eq!(
        store
            .put_item(
                "pr-watch-github",
                "github.com",
                "github.com",
                "tok-old-file"
            )
            .unwrap(),
        TokenPlace::File
    );
    assert!(dir.join("github.com").is_file());

    store.store.set_rule(StoreRule::Working);
    let place = store
        .put_item("pr-watch-github", "github.com", "github.com", "tok-store")
        .unwrap();

    assert_eq!(place, TokenPlace::Store);
    assert!(!dir.join("github.com").exists());
    let kept = store
        .get_item("pr-watch-github", "github.com", "github.com")
        .unwrap()
        .unwrap();
    assert_eq!(kept.value, "tok-store");
    assert_eq!(kept.place, TokenPlace::Store);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn store_beats_private_file_and_file_fallback_works_when_store_is_empty_or_fails() {
    let dir = temp_tokens_dir("promote");
    let mock = FakeSecretStore::new(StoreRule::Working);
    mock.seed("pr-watch-github", "github.com", "tok-store");
    let store = TokenStore::with_local_cache(mock, Some(dir.clone()));
    super::file::PrivateFiles::in_dir(&dir)
        .write("github.com", "tok-file")
        .unwrap();

    let kept = store
        .get_item("pr-watch-github", "github.com", "github.com")
        .unwrap()
        .unwrap();
    assert_eq!(kept.value, "tok-store");
    assert_eq!(kept.place, TokenPlace::Store);
    assert_eq!(store.store.read_count(), 1);

    let fallback_dir = temp_tokens_dir("fallback-empty");
    let empty_store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::Working),
        Some(fallback_dir.clone()),
    );
    super::file::PrivateFiles::in_dir(&fallback_dir)
        .write("github.com", "tok-file-only")
        .unwrap();
    let from_empty = empty_store
        .get_item("pr-watch-github", "github.com", "github.com")
        .unwrap()
        .unwrap();
    assert_eq!(from_empty.value, "tok-file-only");
    assert_eq!(from_empty.place, TokenPlace::File);

    empty_store.promote_private_files();
    assert!(!fallback_dir.join("github.com").exists());
    let promoted = empty_store
        .get_item("pr-watch-github", "github.com", "github.com")
        .unwrap()
        .unwrap();
    assert_eq!(promoted.value, "tok-file-only");
    assert_eq!(promoted.place, TokenPlace::Store);

    let failed_dir = temp_tokens_dir("fallback-failed");
    let failing_store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("locked")),
        Some(failed_dir.clone()),
    );
    super::file::PrivateFiles::in_dir(&failed_dir)
        .write("github.com", "tok-when-locked")
        .unwrap();
    let from_failed = failing_store
        .get_item("pr-watch-github", "github.com", "github.com")
        .unwrap()
        .unwrap();
    assert_eq!(from_failed.value, "tok-when-locked");
    assert_eq!(from_failed.place, TokenPlace::File);

    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    let _ = std::fs::remove_dir_all(fallback_dir.parent().unwrap());
    let _ = std::fs::remove_dir_all(failed_dir.parent().unwrap());
}

#[cfg(unix)]
#[test]
fn private_file_and_folder_keep_strict_permissions_even_over_wider_file() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_tokens_dir("perms");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("github.com");
    std::fs::write(&target, "old").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();

    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("no store")),
        Some(dir.clone()),
    );
    let place = store
        .put_item("pr-watch-github", "github.com", "github.com", "tok-secret")
        .unwrap();

    assert_eq!(place, TokenPlace::File);
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn twenty_reads_in_a_minute_ask_the_store_once_and_reset_on_put_forget_or_expiry() {
    let dir = temp_tokens_dir("cache-ttl");
    let mock = FakeSecretStore::new(StoreRule::Working);
    mock.seed("pr-watch-github", "github.com", "tok-1");
    let store = TokenStore::with_local_cache(mock, Some(dir.clone()));
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");

    for _ in 0..20 {
        let got = store
            .get_item("pr-watch-github", "github.com", "github.com")
            .unwrap()
            .unwrap();
        assert_eq!(got.value, "tok-1");
    }
    assert_eq!(store.store.read_count(), 1);

    store
        .put_item("pr-watch-github", "github.com", "github.com", "tok-2")
        .unwrap();
    let reads_after_put = store.store.read_count();
    assert_eq!(
        store
            .get_item("pr-watch-github", "github.com", "github.com")
            .unwrap()
            .unwrap()
            .value,
        "tok-2"
    );
    assert_eq!(store.store.read_count(), reads_after_put);

    store
        .forget_item("pr-watch-github", "github.com", "github.com")
        .unwrap();
    store.store.seed("pr-watch-github", "github.com", "tok-3");
    assert_eq!(
        store
            .get_item("pr-watch-github", "github.com", "github.com")
            .unwrap()
            .unwrap()
            .value,
        "tok-3"
    );
    assert_eq!(store.store.read_count(), reads_after_put + 1);

    std::env::set_var("PRW_NOW", "2026-12-19T10:01:00Z");
    assert_eq!(
        store
            .get_item("pr-watch-github", "github.com", "github.com")
            .unwrap()
            .unwrap()
            .value,
        "tok-3"
    );
    assert_eq!(store.store.read_count(), reads_after_put + 2);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[cfg(windows)]
#[test]
fn real_windows_credential_manager_round_trips_and_forgets() {
    use super::store::SystemStore;
    let service = format!("pr-watch-test-{}", std::process::id());
    let account = "test-host";
    let store = SystemStore;
    let _ = store.delete(&service, account);

    store.put(&service, account, "tok-win-1").expect("put 1");
    assert_eq!(
        store.get(&service, account).expect("get 1").as_deref(),
        Some("tok-win-1")
    );

    store.put(&service, account, "tok-win-2").expect("put 2");
    assert_eq!(
        store.get(&service, account).expect("get 2").as_deref(),
        Some("tok-win-2")
    );

    store.delete(&service, account).expect("delete");
    assert_eq!(store.get(&service, account).expect("get 3"), None);
}

#[test]
fn promote_preserves_unsanitized_host_account_with_port() {
    let dir = temp_tokens_dir("port-host");
    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("no store")),
        Some(dir.clone()),
    );
    let place = store
        .put_item(
            "pr-watch-github",
            "ghe.example.com:8443",
            "ghe.example.com:8443",
            "tok-port",
        )
        .unwrap();
    assert_eq!(place, TokenPlace::File);
    assert!(dir.join("ghe.example.com_8443").is_file());

    store.store.set_rule(StoreRule::Working);
    store.promote_private_files();

    assert!(!dir.join("ghe.example.com_8443").exists());
    assert_eq!(
        store
            .store
            .stored("pr-watch-github", "ghe.example.com:8443")
            .as_deref(),
        Some("tok-port")
    );
    assert_eq!(
        store
            .store
            .stored("pr-watch-github", "ghe.example.com_8443"),
        None
    );
    let kept = store
        .get_item(
            "pr-watch-github",
            "ghe.example.com:8443",
            "ghe.example.com:8443",
        )
        .unwrap()
        .unwrap();
    assert_eq!(kept.value, "tok-port");
    assert_eq!(kept.place, TokenPlace::Store);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn old_jira_file_moves_in_strict_order_and_recovers_after_interruption() {
    let dir = temp_tokens_dir("jira-migrate");
    let root = dir.parent().unwrap().to_path_buf();
    let old_file = root.join(".config").join("jira").join("credentials");
    std::fs::create_dir_all(old_file.parent().unwrap()).unwrap();
    std::fs::write(&old_file, "JIRA_EMAIL=a@b.c\nJIRA_TOKEN=tok-old\n").unwrap();

    let failing_put =
        TokenStore::with_local_cache(FakeSecretStore::new(StoreRule::FailPut("store down")), None);
    failing_put.migrate_old_jira_from(&old_file);
    assert!(
        old_file.is_file(),
        "put failed with no fallback -> file untouched"
    );

    let wrong_readback = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::WrongReadBack(
            "{\"email\":\"a@b.c\",\"token\":\"other\"}",
        )),
        None,
    );
    wrong_readback.migrate_old_jira_from(&old_file);
    assert!(old_file.is_file(), "read-back mismatch -> file untouched");

    let working =
        TokenStore::with_local_cache(FakeSecretStore::new(StoreRule::Working), Some(dir.clone()));
    working.migrate_old_jira_from(&old_file);
    assert!(!old_file.exists(), "equal read-back deletes old file");
    assert!(old_file.parent().unwrap().is_dir(), "folder stays");
    assert_eq!(
        working.store.call_log(),
        vec![
            "get:pr-watch-jira/jira",
            "put:pr-watch-jira/jira",
            "get:pr-watch-jira/jira",
            "get:pr-watch-jira/jira",
        ]
    );
    let kept = working.get_jira_owner_only().unwrap().unwrap();
    assert_eq!(kept.login.email, "a@b.c");
    assert_eq!(kept.login.token, "tok-old");
    assert_eq!(kept.place, TokenPlace::Store);

    let reads_before = working.store.read_count();
    working.migrate_old_jira_from(&old_file);
    assert_eq!(
        working.store.read_count(),
        reads_before,
        "second start does nothing"
    );

    std::fs::write(&old_file, "JIRA_EMAIL=a@b.c\nJIRA_TOKEN=tok-old\n").unwrap();
    working.migrate_old_jira_from(&old_file);
    assert!(!old_file.exists(), "resumed start removes equal old file");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn old_jira_file_stays_when_owner_holds_a_different_login_and_serves_before_move() {
    let dir = temp_tokens_dir("jira-conflict");
    let root = dir.parent().unwrap().to_path_buf();
    let old_file = root.join(".config").join("jira").join("credentials");
    std::fs::create_dir_all(old_file.parent().unwrap()).unwrap();
    std::fs::write(&old_file, "JIRA_EMAIL=old@b.c\nJIRA_TOKEN=tok-old\n").unwrap();

    let empty_owner =
        TokenStore::with_local_cache(FakeSecretStore::new(StoreRule::Working), Some(dir.clone()));
    let fallback = empty_owner
        .get_jira_with_old(Some(&old_file))
        .unwrap()
        .unwrap();
    assert_eq!(fallback.login.email, "old@b.c");
    assert_eq!(fallback.login.token, "tok-old");
    assert_eq!(fallback.place, TokenPlace::File);

    let conflict =
        TokenStore::with_local_cache(FakeSecretStore::new(StoreRule::Working), Some(dir.clone()));
    conflict.put_jira("new@b.c", "tok-new").unwrap();
    conflict.migrate_old_jira_from(&old_file);

    assert!(old_file.is_file(), "different owner login keeps old file");
    let kept = conflict.get_jira_owner_only().unwrap().unwrap();
    assert_eq!(kept.login.email, "new@b.c");
    assert_eq!(kept.login.token, "tok-new");
    let _ = std::fs::remove_dir_all(&root);
}

fn github_item(store: &TokenStore<FakeSecretStore>) -> Result<Option<String>, Failed> {
    let kept = store.get_item("pr-watch-github", "github.com", "github.com")?;
    Ok(kept.map(|kept| kept.value))
}

fn store_with_a_copy_read_at_ten() -> TokenStore<FakeSecretStore> {
    let fake = FakeSecretStore::new(StoreRule::Working);
    fake.seed("pr-watch-github", "github.com", "made-up-token");
    let store = TokenStore::with_local_cache(fake, None);
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    assert_eq!(github_item(&store).unwrap().unwrap(), "made-up-token");
    store
}

#[test]
fn a_failing_store_leaves_the_last_copy_in_use_and_is_asked_once_a_minute() {
    let store = store_with_a_copy_read_at_ten();
    store
        .store
        .set_rule(StoreRule::FailAll("the keychain is locked"));

    std::env::set_var("PRW_NOW", "2026-12-19T10:02:00Z");
    for _ in 0..6 {
        assert_eq!(github_item(&store).unwrap().unwrap(), "made-up-token");
    }
    assert_eq!(store.store.read_count(), 2, "one ask for six reads");

    std::env::set_var("PRW_NOW", "2026-12-19T10:03:00Z");
    assert_eq!(github_item(&store).unwrap().unwrap(), "made-up-token");
    assert_eq!(store.store.read_count(), 3, "asked again a minute later");
}

#[test]
fn an_item_the_store_no_longer_has_drops_its_copy() {
    let store = store_with_a_copy_read_at_ten();
    store.store.delete("pr-watch-github", "github.com").unwrap();

    std::env::set_var("PRW_NOW", "2026-12-19T10:02:00Z");
    assert_eq!(github_item(&store).unwrap(), None);

    store
        .store
        .set_rule(StoreRule::FailAll("the keychain is locked"));
    assert!(github_item(&store).is_err(), "the copy is gone");
}

#[test]
fn a_failing_store_with_no_copy_is_an_error_with_its_words() {
    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("the keychain is locked")),
        None,
    );

    let failed = github_item(&store).expect_err("a failure is not a missing token");

    assert_eq!(failed.to_string(), "the keychain is locked");
}

#[test]
fn an_outage_of_the_store_is_logged_at_its_start_and_its_end() {
    let store = store_with_a_copy_read_at_ten();
    let ((), lines) = prw_core::log::captured(|| {
        store
            .store
            .set_rule(StoreRule::FailAll("the keychain is locked"));
        for now in ["2026-12-19T10:02:00Z", "2026-12-19T10:03:00Z"] {
            std::env::set_var("PRW_NOW", now);
            github_item(&store).unwrap();
        }
        store.store.set_rule(StoreRule::Working);
        for now in ["2026-12-19T10:04:00Z", "2026-12-19T10:05:00Z"] {
            std::env::set_var("PRW_NOW", now);
            github_item(&store).unwrap();
        }
    });

    assert_eq!(
        lines,
        [
            "keychain: pr-watch-github for github.com cannot be read: the keychain is locked",
            "keychain: pr-watch-github for github.com is read again",
        ]
    );
}

#[test]
fn a_failing_store_keeps_the_old_jira_file_and_gets_no_write() {
    let dir = temp_tokens_dir("jira-locked");
    let root = dir.parent().unwrap().to_path_buf();
    let old_file = root.join("credentials");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(&old_file, "JIRA_EMAIL=old@b.c\nJIRA_TOKEN=tok-old\n").unwrap();
    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("the keychain is locked")),
        Some(dir.clone()),
    );

    store.migrate_old_jira_from(&old_file);

    assert_eq!(store.store.call_log(), ["get:pr-watch-jira/jira"]);
    assert!(old_file.is_file());
    assert!(!dir.join("jira").exists(), "no private file either");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_computer_with_no_password_store_has_no_token_and_a_locked_store_fails() {
    use super::store::{password_of, removed_of};

    let locked = keyring::Error::NoStorageAccess("the store is locked".into());

    assert_eq!(
        password_of(Err(keyring::Error::NoDefaultStore)).unwrap(),
        None
    );
    assert_eq!(password_of(Err(keyring::Error::NoEntry)).unwrap(), None);
    let failed = password_of(Err(locked)).expect_err("a locked store is no answer");
    assert!(
        failed.to_string().contains("the store is locked"),
        "{failed}"
    );
    assert!(removed_of(Err(keyring::Error::NoDefaultStore)).is_ok());
    assert!(removed_of(Err(keyring::Error::NoEntry)).is_ok());
    assert!(removed_of(Err(keyring::Error::NoStorageAccess("locked".into()))).is_err());
}

#[test]
fn security_store_rejects_unsafe_account_and_service_without_spawning() {
    let s = testkit::Sandbox::answering(&json!([]));
    let program = s.fake("fake-security");
    let program = program.to_str().unwrap();

    for bad in [
        "bad\"host",
        "bad'host",
        "bad\nhost",
        "bad\rhost",
        "bad\0host",
        "bad host",
        "bad\\host",
        "bad#host",
        "-flag",
        "",
    ] {
        assert!(
            super::store::security_store(program, "pr-watch-github", bad, "tok").is_err(),
            "account {bad:?} must be rejected"
        );
        assert!(
            super::store::security_store(program, bad, "github.com", "tok").is_err(),
            "service {bad:?} must be rejected"
        );
    }

    assert!(s.security_calls().is_empty(), "{:?}", s.security_calls());
}

#[test]
fn secret_types_redact_values_in_debug() {
    let entry = super::file::PrivateEntry {
        account: "github.com".into(),
        value: "ghp_super_secret_value".into(),
    };
    let entry_dbg = format!("{entry:?}");
    assert!(!entry_dbg.contains("ghp_super_secret_value"), "{entry_dbg}");
    assert!(entry_dbg.contains("<redacted>"), "{entry_dbg}");

    let jira = super::jira::JiraLoginData {
        email: "user@example.test".into(),
        token: "jira_super_secret_token".into(),
    };
    let jira_dbg = format!("{jira:?}");
    assert!(!jira_dbg.contains("jira_super_secret_token"), "{jira_dbg}");
    assert!(jira_dbg.contains("<redacted>"), "{jira_dbg}");

    let kept_jira = super::jira::KeptJira {
        login: jira,
        place: TokenPlace::Store,
    };
    let kept_jira_dbg = format!("{kept_jira:?}");
    assert!(
        !kept_jira_dbg.contains("jira_super_secret_token"),
        "{kept_jira_dbg}"
    );
    assert!(kept_jira_dbg.contains("<redacted>"), "{kept_jira_dbg}");

    let kept = super::KeptToken {
        value: "ghp_another_secret".into(),
        place: TokenPlace::File,
    };
    let kept_dbg = format!("{kept:?}");
    assert!(!kept_dbg.contains("ghp_another_secret"), "{kept_dbg}");
    assert!(kept_dbg.contains("<redacted>"), "{kept_dbg}");
}

#[cfg(unix)]
#[test]
fn private_files_write_creates_0700_tokens_dir_from_scratch() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_tokens_dir("fresh-tokens-dir");
    assert!(!dir.exists());

    super::file::PrivateFiles::in_dir(&dir)
        .write("github.com", "tok-fresh")
        .unwrap();

    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(dir.join("github.com"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn forget_item_succeeds_when_private_file_is_removed_and_store_is_unavailable() {
    let dir = temp_tokens_dir("forget-headless");
    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("No default store has been set")),
        Some(dir.clone()),
    );
    assert_eq!(
        store
            .put_item("pr-watch-github", "github.com", "github.com", "tok-file")
            .unwrap(),
        TokenPlace::File
    );
    assert!(dir.join("github.com").is_file());

    store
        .forget_item("pr-watch-github", "github.com", "github.com")
        .expect("removing the private file succeeds even without OS store");
    assert!(!dir.join("github.com").exists());
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn slack_oauth_record_and_plain_xoxp_round_trip_without_argv_leak() {
    let s = testkit::Sandbox::answering(&json!([]));
    let dir = prw_types::fresh_dir("prw-slack-kc");
    let state = prw_types::statedir::StateDir::new(&dir);
    let kc = Keychain::in_dir(&state);

    let place = kc.put_slack("xoxp-plain-secret-123456").unwrap();
    assert_eq!(place, TokenPlace::Store);
    assert_eq!(kc.slack_place(), TokenPlace::Store);
    assert_eq!(
        kc.get_slack().unwrap().as_deref(),
        Some("xoxp-plain-secret-123456")
    );
    for call in s.security_calls() {
        assert!(
            !call.join(" ").contains("xoxp-plain-secret-123456"),
            "{call:?}"
        );
    }

    let record = super::slack::SlackTokenRecord {
        access_token: "xoxe.xoxp-1-access-secret".into(),
        refresh_token: "xoxe-1-refresh-secret".into(),
        expires_at: 1_800_000_000,
        client_id: "1234.5678".into(),
    };
    let dbg = format!("{record:?}");
    assert!(!dbg.contains("access-secret"), "{dbg}");
    assert!(!dbg.contains("refresh-secret"), "{dbg}");
    assert_eq!(kc.put_slack_record(&record).unwrap(), TokenPlace::Store);
    let kept = kc.get_slack_record().unwrap().unwrap();
    assert_eq!(kept.record, record);
    assert_eq!(kept.place, TokenPlace::Store);
    assert_eq!(
        kc.get_slack().unwrap().as_deref(),
        Some("xoxe.xoxp-1-access-secret")
    );
}

#[test]
fn slack_token_falls_back_to_private_file_and_promotes_to_slack_service() {
    let dir = temp_tokens_dir("slack-promote");
    let store = TokenStore::with_local_cache(
        FakeSecretStore::new(StoreRule::FailAll("locked")),
        Some(dir.clone()),
    );
    let place = store.put_slack("xoxp-file-token").unwrap();
    assert_eq!(place, TokenPlace::File);
    assert_eq!(store.slack_place(), TokenPlace::File);
    assert_eq!(
        store
            .get_slack_record()
            .unwrap()
            .unwrap()
            .record
            .access_token,
        "xoxp-file-token"
    );
    assert!(dir.join("slack").is_file());

    store.store.set_rule(StoreRule::Working);
    store.promote_private_files();
    assert!(!dir.join("slack").exists());
    assert_eq!(
        store.get_item("pr-watch-github", "slack", "slack").unwrap(),
        None
    );
    let kept = store.get_slack_record().unwrap().unwrap();
    assert_eq!(kept.place, TokenPlace::Store);
    assert_eq!(kept.record.access_token, "xoxp-file-token");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn forget_slack_leaves_github_and_jira_untouched() {
    let dir = temp_tokens_dir("slack-forget");
    let store =
        TokenStore::with_local_cache(FakeSecretStore::new(StoreRule::Working), Some(dir.clone()));
    store
        .put_item("pr-watch-github", "github.com", "github.com", "ghp-keep")
        .unwrap();
    store.put_jira("me@example.test", "jira-keep").unwrap();
    store.put_slack("xoxp-drop").unwrap();

    store.forget_slack().unwrap();
    assert_eq!(store.get_slack_record().unwrap(), None);
    assert_eq!(
        store
            .get_item("pr-watch-github", "github.com", "github.com")
            .unwrap()
            .unwrap()
            .value,
        "ghp-keep"
    );
    assert_eq!(
        store.get_jira_owner_only().unwrap().unwrap().login.token,
        "jira-keep"
    );

    store.put_slack("xoxp-stay").unwrap();
    store
        .forget_item("pr-watch-github", "github.com", "github.com")
        .unwrap();
    store.forget_jira_with_old(None).unwrap();
    assert_eq!(
        store
            .get_slack_record()
            .unwrap()
            .unwrap()
            .record
            .access_token,
        "xoxp-stay"
    );
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}
