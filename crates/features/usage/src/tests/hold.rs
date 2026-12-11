use mockall::predicate::eq;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::PlanError;
use prw_store::store;

use super::*;

const NOW: i64 = 1_793_793_600;
const SATURDAY_NOON: i64 = 1_794_052_800;
const DAY: i64 = 86_400;

struct World {
    dir: std::path::PathBuf,
    state_dir: StateDir,
    conn: Db,
}

impl World {
    fn new(name: &str, read: bool) -> World {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let dir = std::env::temp_dir().join(format!("prw-hold-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
        let state_dir = StateDir::new(&dir);
        Settings::put(&state_dir, &["usage", "read"], json!(read)).unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        World {
            dir,
            state_dir,
            conn,
        }
    }

    fn told_day(&self) -> serde_json::Value {
        TOLD_DAY.get(&self.conn).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

fn held() -> Held {
    Held {
        limit: "week budget",
        until: SATURDAY_NOON,
    }
}

fn told(times: usize) -> MockNotifier {
    let mut notifier = MockNotifier::new();
    let notice = Notice {
        message: "PR Watch waits for its week budget until about Sat 12:00".into(),
        ..Notice::default()
    };
    notifier
        .expect_send()
        .with(eq("PR Watch"), eq(notice))
        .times(times)
        .return_const(());
    notifier
}

#[test]
fn a_wait_is_told_once_a_day_with_its_words() {
    let mut w = World::new("once", true);
    let (link, notifier) = (MockProvider::new(), told(1));
    let hold = Hold::new(&w.state_dir, &link, &notifier);

    hold.tell(&mut w.conn, &held(), NOW).unwrap();
    hold.tell(&mut w.conn, &held(), NOW + 3600).unwrap();

    assert_eq!(w.told_day(), json!("2026-11-04"));
}

#[test]
fn the_next_day_tells_again() {
    let mut w = World::new("next", true);
    let (link, notifier) = (MockProvider::new(), told(2));
    let hold = Hold::new(&w.state_dir, &link, &notifier);

    hold.tell(&mut w.conn, &held(), NOW).unwrap();
    hold.tell(&mut w.conn, &held(), NOW + DAY).unwrap();

    assert_eq!(w.told_day(), json!("2026-11-05"));
}

#[test]
fn with_notifications_off_nothing_is_sent() {
    let mut w = World::new("off", true);
    Settings::put(&w.state_dir, &["notifications"], json!(false)).unwrap();
    let (link, notifier) = (MockProvider::new(), told(0));

    Hold::new(&w.state_dir, &link, &notifier)
        .tell(&mut w.conn, &held(), NOW)
        .unwrap();

    assert_eq!(w.told_day(), json!("2026-11-04"));
}

#[test]
fn with_the_read_off_nothing_waits_and_the_plan_is_not_read() {
    let mut w = World::new("unread", false);
    let (link, notifier) = (MockProvider::new(), MockNotifier::new());

    let answer = Hold::new(&w.state_dir, &link, &notifier).check(&mut w.conn, "review", NOW, &[]);

    assert_eq!(answer, Ok(None));
}

#[test]
fn a_plan_that_cannot_be_read_holds_nothing() {
    let mut w = World::new("nonet", true);
    let mut link = MockProvider::new();
    link.expect_plan().returning(|| Err(PlanError::NoNetwork));
    let notifier = MockNotifier::new();

    let answer = Hold::new(&w.state_dir, &link, &notifier).check(&mut w.conn, "review", NOW, &[]);

    assert_eq!(answer, Ok(None));
}

#[test]
fn waiting_reads_the_kept_wait_of_a_kind_only_until_it_ends() {
    let w = World::new("waiting-read", true);
    prw_store::keep::Keep::on(&w.conn)
        .note_put(
            crate::held::WAITS,
            "fix",
            &json!({"limit": "week stop", "until": NOW + 600}).to_string(),
        )
        .unwrap();

    assert!(Held::waiting(&w.conn, "fix", NOW).is_some());
    assert!(Held::waiting(&w.conn, "plan", NOW).is_none());
    assert!(Held::waiting(&w.conn, "fix", NOW + 601).is_none());
}
