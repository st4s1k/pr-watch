use std::path::PathBuf;

use prw_core::session::StartError;
use prw_core::state::table_of;
use prw_core::table::Who;
use prw_store::keep::Keep;
use serde_json::json;

use super::*;
use crate::runparts::{programs_with_claude, sessions_starting, RunParts};
use crate::work::Work;

const KEY: &str = "PRJ-7";
const T0: i64 = 1_000_000;

struct World {
    path: PathBuf,
    dir: prw_types::statedir::StateDir,
    conn: Db,
    reg: Registry,
}

impl World {
    fn at_local(name: &str) -> World {
        let path = prw_types::fresh_dir(&format!("prw-local-done-{name}"));
        let dir = prw_types::statedir::StateDir::new(path.clone());
        let skill = dir.session_skills().join("skills/prw-local-work");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-local-work\n---\n").unwrap();
        std::env::set_var("HOME", &path);
        std::fs::write(
            dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/ops", "name": "ops"}]}).to_string(),
        )
        .unwrap();
        let work = dir.ticket_work(&KEY.parse().unwrap());
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
        let conn = prw_store::store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        let mut world = World {
            path,
            dir,
            conn,
            reg,
        };
        world.go("plan");
        world.go("by_hand");
        world
    }

    fn fix_at_local(name: &str) -> World {
        let mut world = World::at_local(name);
        world.check(&RunParts::new(), &[], false);
        assert_eq!(world.step(), "done");
        Reopen {
            state_dir: &world.dir,
            key: KEY,
        }
        .back(&mut world.conn, &world.reg, Who::You, "a fix", T0 + 5)
        .unwrap();
        world.go("by_hand");
        world
    }

    fn go(&mut self, event: &str) {
        prw_store::door::Call {
            tbl: TABLE,
            key: KEY,
            event,
            by: "session:S-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut self.conn, &self.reg, T0)
        .unwrap();
    }

    fn check(&mut self, parts: &RunParts, live: &[Record], starts: bool) -> Vec<String> {
        let data = json!({"rows": [{
            "key": KEY, "title": "Sign it", "mine": true, "components": [],
            "status": "Done", "category": read::DONE
        }]});
        let run = parts.run(&self.dir, None);
        let flow = Flow {
            run: &run,
            reg: &self.reg,
            now: T0 + 10,
        };
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        if starts {
            return flow.follow_on(&mut self.conn, &data, &shelf, live, &Listing::NotRead);
        }
        let rows = read::all(&data);
        flow.passes(&mut self.conn, &shelf, live, &rows, &[], &Listing::NotRead)
    }

    fn put_pr(&self, stored: &str) {
        Keep::on(&self.conn)
            .put_picture(prw_pr::engine::PR, "ops#7", T0, stored)
            .unwrap();
    }

    fn step(&self) -> String {
        Ticket::of(&self.conn, KEY).kept_state().unwrap().into()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn starting(times: usize, answer: fn() -> Result<(), StartError>) -> RunParts {
    RunParts {
        sessions: sessions_starting(times, answer),
        programs: programs_with_claude(),
        ..RunParts::new()
    }
}

#[test]
fn a_fix_asked_for_while_jira_says_done_starts_its_local_work_before_it_can_end() {
    let mut world = World::fix_at_local("fix-starts");
    assert_eq!(Work::of(&world.conn, KEY).unwrap().branch, "PRJ-7-fix");

    let lines = world.check(&starting(1, || Ok(())), &[], true);
    assert_eq!(world.step(), "local", "{lines:?}");
    assert!(LocalWork::ran(&world.conn, KEY), "{lines:?}");

    let live = Record::live(&world.conn).unwrap();
    assert_eq!(live.len(), 1);
    world.check(&RunParts::new(), &live, false);
    assert_eq!(world.step(), "local", "its session works");

    world.check(&RunParts::new(), &[], false);
    assert_eq!(world.step(), "done", "its session ended");
}

#[test]
fn a_fix_whose_local_work_did_not_start_stays_and_is_started_again() {
    let mut world = World::fix_at_local("fix-start-fails");
    for _ in 0..2 {
        let fails = starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
        let lines = world.check(&fails, &[], true);
        assert_eq!(world.step(), "local", "{lines:?}");
        assert!(!LocalWork::ran(&world.conn, KEY), "{lines:?}");
    }
}

#[test]
fn a_ticket_at_local_work_ends_on_jiras_done_only_when_it_is_known_to_have_no_open_pr() {
    let mut world = World::at_local("unread-pr");
    let open = prw_pr::picture::Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        ..prw_pr::picture::Picture::default()
    };

    world.put_pr("not json");
    assert_eq!(
        world.check(&RunParts::new(), &[], false),
        ["PRJ-7: stays at Local work: what is stored about ops#7 could not be read"]
    );
    assert_eq!(world.step(), "local");

    world.put_pr(&serde_json::to_string(&open).unwrap());
    assert_eq!(
        world.check(&RunParts::new(), &[], false),
        Vec::<String>::new()
    );
    assert_eq!(world.step(), "local", "its PR is open");

    world
        .conn
        .write(|tx| tx.exec("DELETE FROM pictures WHERE key = 'ops#7'", []))
        .unwrap();
    world.check(&RunParts::new(), &[], false);
    assert_eq!(world.step(), "done");
}
