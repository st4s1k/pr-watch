use std::sync::Mutex;

use prw_types::statedir::StateDir;

use super::{captured, save_failed_to, Logs, OrLog};

static HOOKED: Mutex<Vec<(String, String, String)>> = Mutex::new(Vec::new());

fn record(dir: &StateDir, what: &str, detail: &str) {
    HOOKED.lock().unwrap().push((
        dir.join("").display().to_string(),
        what.to_string(),
        detail.to_string(),
    ));
}

#[test]
fn or_log_records_place_and_hook() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-orlog-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    Logs::new(&state).init();
    save_failed_to(record);

    let line_before = line!() + 2;
    let ((), lines) = captured(|| {
        Err::<(), &str>("disk full").or_log("refused note");
    });

    let _ = std::fs::remove_dir_all(state.join(""));
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].contains("save failed (refused note) at ")
            && lines[0].contains(&format!("orlog.rs:{line_before}: disk full")),
        "{lines:?}"
    );
    let hooked = HOOKED.lock().unwrap();
    assert_eq!(hooked.len(), 1);
    assert_eq!(hooked[0].1, "refused note");
    assert!(
        hooked[0].2.contains("disk full")
            && hooked[0].2.contains(&format!("orlog.rs:{line_before}")),
        "{:?}",
        hooked[0]
    );
}
