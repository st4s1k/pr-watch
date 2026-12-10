use prw_core::cli::provider::MockProvider;
use prw_core::plan::Plan;
use prw_store::keep;
use prw_store::store;

use super::*;

const NOW: i64 = 1_793_793_600;
const WEEK_RESET: &str = "2026-11-08T00:00:00+00:00";

fn plan(window: bool, kind: Option<&str>) -> Plan {
    Plan {
        week: 37.0,
        week_reset: WEEK_RESET.into(),
        window: window.then_some(52.0),
        window_reset: window.then(|| "2026-11-04T14:00:00.000000+00:00".into()),
        kind: kind.map(String::from),
    }
}

struct FakeAgyUsage;

impl AgyUsage for FakeAgyUsage {
    fn groups(&self, _state_dir: &StateDir) -> Vec<UsageGroup> {
        Vec::new()
    }
}

fn lines_of(name: &str, read: Plan, prep: impl FnOnce(&StateDir, &Db)) -> Vec<String> {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = std::env::temp_dir().join(format!("prw-answer-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    let state_dir = StateDir::new(&dir);
    Settings::put(&state_dir, &["usage", "read"], json!(true)).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    prep(&state_dir, &conn);
    let mut link = MockProvider::new();
    link.expect_plan().returning(move || Ok(read.clone()));

    let tab = Answer::new(&mut conn, &state_dir, &link, &FakeAgyUsage, NOW, &[])
        .json()
        .unwrap();

    drop(conn);
    std::fs::remove_dir_all(&dir).ok();
    assert!(tab["failed"].is_null(), "{tab}");
    serde_json::from_value(tab["lines"].clone()).unwrap()
}

fn head_of(name: &str, read: Plan) -> String {
    lines_of(name, read, |_, _| {}).remove(0)
}

fn learned(conn: &Db) {
    for span in Span::ALL {
        keep::Keep::on(conn)
            .note_put("usage-per-point", span.name(), "2.0")
            .unwrap();
    }
}

#[test]
fn the_tab_shows_only_the_limits_the_plan_has_with_its_name() {
    let week = "Your whole week: 37 % used · resets Sun 00:00";
    assert_eq!(
        head_of("ultra", plan(false, Some("ultra"))),
        format!("Ultra · {week} · read 12:00")
    );
    assert_eq!(
        head_of("max", plan(false, Some("max"))),
        format!("Max · {week} · read 12:00")
    );
    assert_eq!(
        head_of("pro", plan(true, Some("pro"))),
        format!("Pro · {week} · 5 h window 52 % · read 12:00")
    );
    assert_eq!(
        head_of("none", plan(true, None)),
        format!("{week} · 5 h window 52 % · read 12:00")
    );
}

#[test]
fn the_share_line_shows_only_without_a_limit() {
    let share = "of your week on this Mac";
    let free = lines_of("share-free", plan(true, None), |_, conn| learned(conn));
    assert!(free.iter().any(|line| line.contains(share)), "{free:?}");
    let limited = lines_of("share-limited", plan(true, None), |state_dir, conn| {
        learned(conn);
        Settings::put(state_dir, &["usage", "week"], json!(20)).unwrap();
        Settings::put(state_dir, &["usage", "window"], json!(10)).unwrap();
    });
    assert!(
        limited.iter().all(|line| !line.contains("PR Watch:")),
        "{limited:?}"
    );
}
