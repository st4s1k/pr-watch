use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::door::Call;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::store;
use prw_sessions::record::Record;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

#[test]
fn the_ordinals_read_as_people_say_them() {
    let said: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111]
        .into_iter()
        .map(ordinal)
        .collect();
    assert_eq!(
        said,
        ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "101st", "111th"]
    );
}

#[test]
fn build_by_itself_builds_a_ready_plan_inside_the_working_hours_only() {
    let path = std::env::temp_dir().join(format!("prw-auto-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({
            "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
            "tickets": {"auto_build": true}
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in ["plan", "written"] {
        Call {
            tbl: TABLE,
            key: "PRJ-10",
            event,
            by: "session:PRJ-10-orders-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-plan-10.jsonl"), "{}\n").unwrap();
    let record = Record {
        id: "PRJ-10-orders-plan".into(),
        kind: Kind::Plan,
        key: "PRJ-10".into(),
        host: "PRJ-10-orders-plan".into(),
        folder: folder.display().to_string(),
        claude: "claude-plan-10".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let data = json!({"rows": [{"key": "PRJ-10", "mine": true, "category": "indeterminate"}]});
    let night = clock::parse("2026-11-02T22:00:00Z").unwrap();
    let morning = clock::parse("2026-11-02T09:00:00Z").unwrap();

    let mut sessions = MockSessions::new();
    sessions
        .expect_end()
        .times(1)
        .with(eq("PRJ-10-orders-plan"))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.into())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id == "PRJ-10-build"
                && command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == "claude-plan-10")
                && command.iter().any(|arg| arg.contains("Build it"))
        })
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
    };
    let auto = Auto { state_dir: &dir };

    let lines = auto.follow(&reg, &mut conn, &run, &data, night);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-10").kept_state(), Some("plan_ready"));

    let lines = auto.follow(&reg, &mut conn, &run, &data, morning);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-10").kept_state(), Some("build"));

    let again = auto.follow(&reg, &mut conn, &run, &data, morning + 120);
    assert!(again.is_empty(), "once: {again:?}");

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
