use prw_dev::session::agylog::AgyLog;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

#[test]
fn a_log_names_the_conversation_and_the_google_sign_in() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("agylog-{}", std::process::id()));
    let new =
        "Created conversation c-1 (backend=X)\nPrint mode: conversation=c-1, sending message\n";
    let resumed =
        "Print mode: resuming conversation c-1\nPrint mode: conversation=c-1, sending message\n";
    let mentioned = "Print mode: conversation=c-9, sending message\n\
        [Summaries] failed to generate summary for c-1 while reconciling: conversation c-1 not found\n\
        [c-1] Failed to wake idle agent on message: manager is shutting down\n";
    let log = |name: &str, lines: &str, method: &str| {
        let to = dir.join(name);
        fs::create_dir_all(&to).unwrap();
        fs::write(
            to.join("cli-1.log"),
            format!("{lines}authMethod={method}\n"),
        )
        .unwrap();
        to
    };
    let google = log("google", new, "consumer");
    let went_on = log("resumed", resumed, "consumer");
    let other = log("mentioned", mentioned, "consumer");
    let key = log("key", new, "gemini_api_key");
    let since = SystemTime::now() - Duration::from_secs(60);
    let later = SystemTime::now() + Duration::from_secs(3600);
    let found = Some("cli-1.log".to_string());
    assert_eq!(AgyLog::signed_in(&google, "c-1", since), found);
    assert_eq!(AgyLog::signed_in(&went_on, "c-1", since), found);
    assert_eq!(AgyLog::signed_in(&other, "c-1", since), None);
    assert_eq!(AgyLog::signed_in(&google, "c-2", since), None);
    assert_eq!(AgyLog::signed_in(&key, "c-1", since), None);
    assert_eq!(AgyLog::signed_in(&google, "", since), None);
    assert_eq!(AgyLog::signed_in(&google, "c-1", later), None);
    let _ = fs::remove_dir_all(&dir);
}
