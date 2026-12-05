use super::*;
use crate::flow::TABLE;
use crate::read::Read;
use crate::say::OwnerLine;
use crate::stage::Stage;
use prw_core::claudelink::MockClaudeLink;
use prw_core::door::Call;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::store;
use std::path::PathBuf;

const KEY: &str = "PRJ-7";
const T0: i64 = 1_762_074_000;

struct World {
    path: PathBuf,
    dir: StateDir,
    conn: Connection,
    reg: Registry,
}

impl World {
    fn new(name: &str, plan: &str) -> Self {
        let path = std::env::temp_dir().join(format!("prw-steps-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let dir = StateDir::new(&path);
        std::fs::write(
            dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        Read::keep(
            &mut conn,
            &json!({"rows": [{"key": KEY, "title": "Check refunds", "mine": true, "category": "indeterminate", "components": []}]}),
        );
        for (event, by) in [("read", "you"), ("plan", "session:p")] {
            Call {
                tbl: TABLE,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, T0)
            .unwrap();
        }
        let world = Self {
            path,
            dir,
            conn,
            reg,
        };
        world.plan(plan);
        world
    }

    fn plan(&self, plan: &str) {
        let work = self.dir.ticket_work(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("plan.md"), plan).unwrap();
    }

    fn steps(&self) -> Steps {
        Steps::of(&self.dir, &self.conn, KEY)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct Mocks {
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockClaudeLink,
    notifier: MockNotifier,
}

impl Mocks {
    fn new() -> Self {
        Self {
            sessions: MockSessions::new(),
            programs: MockPrograms::new(),
            claude: MockClaudeLink::new(),
            notifier: MockNotifier::new(),
        }
    }

    fn claims<'a>(&'a self, dir: &'a StateDir) -> Claims<'a> {
        Claims {
            state_dir: dir,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        }
    }
}

const THREE: &str =
    "## Steps\n\n- You: Sign the form\n- You: Check the refund flow on staging\n- You: Tell support\n";

#[test]
fn no_agent_step_left_is_your_own_task() {
    let mut world = World::new("own", THREE);
    let mocks = Mocks::new();
    let claims = mocks.claims(&world.dir);
    assert!(world.steps().yours_only());

    let said = Steps::own_if_yours(&claims, &world.reg, &mut world.conn, KEY, T0 + 60);
    assert!(said.is_some_and(|said| said.contains("your own task")));
    assert_eq!(Claims::own_task(&world.conn, KEY).as_deref(), Some(WHY));

    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    assert_eq!(world.steps().line().as_deref(), Some("2 of 3 steps left"));
    Steps::tick(&world.conn, KEY, "Tell support", true).unwrap();
    assert_eq!(
        world.steps().line().as_deref(),
        Some("1 step left: check the refund flow on staging")
    );

    let mut mixed = World::new("own-mixed", "- Agent: Add the flag\n- You: Tell support\n");
    let claims = mocks.claims(&mixed.dir);
    assert_eq!(
        Steps::own_if_yours(&claims, &mixed.reg, &mut mixed.conn, KEY, T0 + 60),
        None
    );
    assert_eq!(Claims::own_task(&mixed.conn, KEY), None);
}

#[test]
fn an_own_task_with_steps_says_yours() {
    let mut world = World::new("says", THREE);
    let mocks = Mocks::new();
    let claims = mocks.claims(&world.dir);
    Steps::own_if_yours(&claims, &world.reg, &mut world.conn, KEY, T0 + 60).unwrap();

    let plan = Plan::of(&world.dir, KEY);
    let said = OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &[],
    }
    .of(&world.conn);
    assert_eq!(said["owner"], "Yours ·");
    assert_eq!(said["say"], "3 of 3 steps left");
    assert_eq!(said["tone"], "you");

    let stage = Stage {
        conn: &world.conn,
        key: KEY,
    }
    .of(&world.dir, None, false)
    .unwrap();
    assert_eq!(stage["text"], "Yours · 3 of 3 steps left");
}
