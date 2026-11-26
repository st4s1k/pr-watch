// Antigravity's quota is read on need (quota_read.rs), never on a timer: the devboard's slow calls make no quota call; a read
// under a minute old is used again; a read that shows a pool at 1 % or more ends its refusal wait. Stand-in calls in a temp
// folder, no real agy.
mod common;
use common::World;
use prw_dev::quota_read::QuotaRead;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::slow::{self, Calls};
use std::fs::{self, File};
use std::time::{Duration, UNIX_EPOCH};

fn sh(script: &str) -> Vec<String> {
    ["sh", "-c", script].map(String::from).to_vec()
}

fn kept(w: &World) -> Option<serde_json::Value> {
    serde_json::from_str(&fs::read_to_string(w.path().join("state/.progress-quota.json")).ok()?)
        .ok()
}

fn runs(w: &World) -> usize {
    fs::read_to_string(w.path().join("ran")).map_or(0, |t| t.lines().count())
}

#[test]
fn an_open_board_makes_no_quota_call() {
    let w = World::new("quota-none");
    let calls = Calls {
        fetch: sh("true"),
        usage: sh("true"),
        series: sh("true"),
        quota_dir: w.path().to_path_buf(),
        catalog: |_| Ok(AgyCatalog::fallback("")),
        newer: |_| false,
    };
    let (wake, woken) = std::sync::mpsc::channel();
    let _slow = slow::start_polling(w.path(), calls, wake, Default::default());
    while woken.recv_timeout(Duration::from_secs(2)).is_ok() {} // every call has run once
    assert!(kept(&w).is_none(), "the slow calls read no quota");
}

#[test]
fn a_read_under_a_minute_old_is_used_again() {
    let w = World::new("quota-fresh");
    let call = sh("echo x >> ran; printf 'Claude and GPT models\\tFive Hour Limit Remaining\\t49%%\\t2026-11-14T00:54:15Z\\n'");
    assert!(QuotaRead::read(w.path(), &call, w.path(), 1_000));
    assert!(
        !QuotaRead::read(w.path(), &call, w.path(), 1_059),
        "59 s later: not made twice"
    );
    assert_eq!(runs(&w), 1);
    assert!(
        QuotaRead::read(w.path(), &call, w.path(), 1_060),
        "a minute later: read again"
    );
    assert_eq!(runs(&w), 2);
    let k = kept(&w).unwrap();
    assert_eq!(
        (k["ok"].clone(), k["at"].as_i64()),
        (true.into(), Some(1_060))
    );
    assert!(k["out"].as_str().unwrap().contains("49%"));
}

#[test]
fn a_failed_read_is_kept_with_its_why() {
    let w = World::new("quota-failed");
    QuotaRead::read(
        w.path(),
        &sh("echo 'not signed in' >&2; exit 1"),
        w.path(),
        5,
    );
    let k = kept(&w).unwrap();
    assert!(
        k["ok"] == false
            && k["err"]
                .as_str()
                .unwrap()
                .ends_with("exit 1: not signed in"),
        "{k}"
    );
}

#[test]
fn fresh_reads_only_the_age() {
    assert!(QuotaRead::fresh(r#"{"at": 100}"#, 130));
    assert!(!QuotaRead::fresh(r#"{"at": 100}"#, 160));
    assert!(!QuotaRead::fresh("", 100) && !QuotaRead::fresh("{", 100));
}

#[test]
fn a_read_that_shows_a_pool_free_ends_its_wait() {
    let w = World::new("quota-wait");
    let now = 1_800_000_000;
    let wait = w.path().join("state/antigravity-gemini-until");
    fs::write(&wait, format!("{}\n", now + 86_400)).unwrap();
    File::options()
        .write(true)
        .open(&wait)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(now as u64 - 3600))
        .unwrap();
    let low = sh("printf 'Gemini Models\\tWeekly Limit Remaining\\t0%%\\t2030-01-01T00:00:00Z\\n'");
    QuotaRead::read(w.path(), &low, w.path(), now);
    assert!(wait.exists(), "0 % left keeps the wait");
    let free =
        sh("printf 'Gemini Models\\tWeekly Limit Remaining\\t1%%\\t2030-01-01T00:00:00Z\\n'");
    QuotaRead::read(w.path(), &free, w.path(), now + 60);
    assert!(!wait.exists(), "1 % left ends it");
}

fn standin_agy(w: &World) {
    let bin = w.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(
        bin.join("agy"),
        format!(
            "#!/bin/sh\necho \"key=${{GEMINI_API_KEY-none}} args=$*\" >> '{}/got'\n",
            w.path().display()
        ),
    )
    .unwrap();
    fs::set_permissions(
        bin.join("agy"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    std::env::set_var("HOME", w.path());
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
}

#[test]
fn the_live_read_never_starts_agy_without_the_key() {
    let w = World::new("quota-nokey");
    standin_agy(&w);
    assert!(!QuotaRead::read_live(w.path(), ""));
    assert!(!w.path().join("got").exists(), "agy never started");
}

#[test]
fn the_live_read_never_starts_agy_while_the_switch_is_off() {
    let w = World::new("quota-off");
    standin_agy(&w);
    assert!(!QuotaRead::read_live(w.path(), "gem-made-up"));
    assert!(!w.path().join("got").exists(), "agy never started");
}

#[test]
fn the_live_read_gives_agy_the_key_and_the_gemini_provider() {
    let w = World::new("quota-key");
    standin_agy(&w);
    fs::write(w.path().join("state/antigravity.on"), "x").unwrap();
    assert!(QuotaRead::read_live(w.path(), "gem-made-up"));
    assert_eq!(
        fs::read_to_string(w.path().join("got")).unwrap(),
        "key=gem-made-up args=-p /usage --settings {\"modelProvider\":\"gemini\"}\n"
    );
}
