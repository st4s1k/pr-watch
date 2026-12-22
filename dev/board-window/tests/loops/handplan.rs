use prw_dev::loops::handholds::HandHolds;
use prw_dev::loops::handplan::{HandItem, HandWorld};
use prw_dev::loops::pick::Pick;
use prw_dev::loops::planfit::PlanFit;
use prw_dev::loops::starts::LaneStart;
use prw_dev::queue::joined::Joined;
use prw_dev::queue::text::slug_of;
use prw_dev::queue::Queue;
use prw_dev::session::{End, Opts};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Fake {
    labels: Vec<String>,
    tasks: Vec<String>,
    fails: bool,
    seeded: u32,
}

impl HandWorld for Fake {
    fn say(&mut self, _line: &str) {}

    fn seed(&mut self) {
        self.seeded += 1;
    }

    fn session(&mut self, task: &str, label: &str, _opts: Opts) -> End {
        self.labels.push(label.to_string());
        self.tasks.push(task.to_string());
        if self.fails {
            return End::stopped("answers/plan".to_string());
        }
        let file = task.split("Write the plan to ").nth(1).unwrap_or("");
        let file = file.split(".md").next().unwrap_or("");
        fs::write(format!("{file}.md"), "the plan").unwrap();
        End {
            result: "READY".to_string(),
            stopped: false,
            ..End::stopped("answers/plan".to_string())
        }
    }

    fn touched(&mut self, _from: &str, _to: &str, _paths: &[String]) -> Option<Vec<String>> {
        Some(vec![])
    }
}

struct World {
    tools: PathBuf,
    ship: Ship,
}

impl World {
    fn new(name: &str) -> World {
        let tools = std::env::temp_dir().join(format!("prw-hand-{name}-{}", std::process::id()));
        fs::create_dir_all(&tools).unwrap();
        let ship = Ship::on(Queue::at(&tools), Lane::of("tools", "1", "", "tools"));
        World { tools, ship }
    }

    fn plan_file(&self) -> String {
        LaneStart(&self.ship).plan_path(&slug_of("One thing"))
    }

    fn answer(&self, size: &str, text: &str, wrong: &str) -> (Fake, i32, String) {
        let mut fake = Fake::default();
        let (code, told) = self.ask(&mut fake, size, text, wrong);
        (fake, code, told)
    }

    fn ask(&self, fake: &mut Fake, size: &str, text: &str, wrong: &str) -> (i32, String) {
        let folder = self.tools.display().to_string();
        HandItem {
            ship: &self.ship,
            folder: &folder,
            pick: Pick {
                name: "one-thing.json".to_string(),
                title: "One thing".to_string(),
                text: text.to_string(),
                size: size.to_string(),
                ..Pick::default()
            },
            w: fake,
            said: String::new(),
        }
        .answer(wrong)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.tools);
    }
}

#[test]
fn an_l_item_starts_one_plan_session_and_single_commit_m_skips_it() {
    let world = World::new("l");
    let (fake, code, told) = world.answer("L", "", "");
    assert_eq!(fake.labels, ["plan"]);
    let ready = format!("READY {}\nlane tools tools\n\nthe plan", world.plan_file());
    assert_eq!((code, told), (0, ready));

    let single_m = World::new("m");
    let (fake, code, told) = single_m.answer("M", "", "");
    assert_eq!(fake.labels, Vec::<String>::new());
    assert_eq!(code, 0);
    assert!(told.starts_with("READY none"), "{told}");
}

#[test]
fn an_s_item_starts_no_session() {
    let world = World::new("s");
    let (fake, code, told) = world.answer("S", "", "");
    assert_eq!(fake.labels, Vec::<String>::new());
    assert_eq!(code, 0);
    assert!(told.starts_with("READY none"), "{told}");
}

#[test]
fn a_wrong_plan_plans_again_with_the_why() {
    let world = World::new("wrong");
    let (fake, ..) = world.answer("L", "", "x");
    assert!(
        fake.tasks[0].contains("found your last plan wrong: x"),
        "{}",
        fake.tasks[0]
    );
}

#[test]
fn part_two_with_a_kept_plan_starts_no_session() {
    let world = World::new("part");
    let text = "Built in 2 parts:\n(1) One; (2) Two.\nPart 1 built 2026-11-30: one.";
    let file = world.plan_file();
    fs::write(&file, "## Part 1\nfirst\n## Part 2\nsecond\n").unwrap();
    let list = PlanFit::of(&Pick {
        title: "One thing".to_string(),
        text: text.to_string(),
        ..Pick::default()
    })
    .list;
    fs::write(PlanFit::beside(&file), PlanFit::kept("abc", &list, "plan")).unwrap();
    let (fake, code, told) = world.answer("M", text, "");
    assert!(fake.labels.is_empty(), "{:?}", fake.labels);
    assert_eq!(code, 0);
    assert!(
        told.contains("## Part 1\nfirst") && told.ends_with("## Part 2\nsecond"),
        "{told}"
    );
}

fn held(world: &World) -> bool {
    HandHolds::holds(&world.tools.join("state"), "one-thing")
}

#[test]
fn a_hand_build_holds_its_item() {
    let world = World::new("hold");
    world.answer("S", "", "");
    assert!(held(&world));
}

#[test]
fn a_failed_plan_lets_its_item_go() {
    let world = World::new("fail");
    let mut fake = Fake {
        fails: true,
        ..Fake::default()
    };
    let (code, told) = world.ask(&mut fake, "L", "", "");
    assert_eq!(code, 1, "{told}");
    assert!(!held(&world));
}

#[test]
fn an_item_a_runner_is_building_is_refused() {
    let world = World::new("busy");
    let state = world.tools.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("queue.log"),
        "2026-11-30 10:00 [tools] start: One thing\n",
    )
    .unwrap();
    let (fake, code, told) = world.answer("M", "", "");
    assert_eq!(fake.labels, Vec::<String>::new());
    assert_eq!(
        (code, told.as_str()),
        (1, "FAILED One thing · a runner is building it now")
    );
    assert!(!held(&world));
    assert_eq!(fake.seeded, 0);
}

#[test]
fn an_item_the_lane_built_and_is_still_shipping_is_refused() {
    let world = World::new("shipping");
    let state = world.tools.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("queue.log"),
        "2026-11-30 10:00 [tools] start: One thing\n\
         2026-11-30 10:20 [tools]   build session: READY abc123 One thing · 1 k tokens\n",
    )
    .unwrap();
    let (fake, code, told) = world.answer("M", "", "");
    assert_eq!(fake.labels, Vec::<String>::new());
    assert_eq!(
        (code, told.as_str()),
        (1, "FAILED One thing · the tools lane is shipping it now")
    );
    assert!(!held(&world));
    assert_eq!(fake.seeded, 0);
}

#[test]
fn an_item_the_lane_has_pushed_is_not_refused_as_shipping() {
    let world = World::new("shipped");
    let state = world.tools.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("queue.log"),
        "2026-11-30 10:00 [tools] start: One thing\n\
         2026-11-30 10:20 [tools]   build session: READY abc123 One thing · 1 k tokens\n\
         2026-11-30 10:40 [tools]   pushed abc123 to main\n",
    )
    .unwrap();
    let (_, code, told) = world.answer("S", "", "");
    assert_eq!(code, 0, "{told}");
}

struct CopyWorld;

impl prw_dev::warmseed::SeedWorld for CopyWorld {
    fn busy(&self, _: &Path) -> bool {
        false
    }
    fn rustc(&self) -> Option<String> {
        Some("rustc 1.99.1".to_string())
    }
    fn clone_dir(&self, from: &Path, to: &Path) -> bool {
        std::process::Command::new("/bin/cp")
            .args(["-R", "-p"])
            .arg(from)
            .arg(to)
            .status()
            .is_ok_and(|s| s.success())
    }
    fn say(&self, _: &str) {}
}

#[test]
fn hand_plan_seeds_a_fresh_worktree_also_without_a_plan() {
    let world = World::new("seed-s");
    let (fake, code, told) = world.answer("S", "", "");
    assert_eq!(code, 0, "{told}");
    assert_eq!(fake.seeded, 1);

    let dir = std::env::temp_dir().join(format!("prw-hand-seed-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tools = dir.join("clone/dev");
    let work = dir.join("work");
    let fresh = work.join("my-item");
    let warm = dir.join("clone/target");
    fs::create_dir_all(&tools).unwrap();
    fs::create_dir_all(&fresh).unwrap();
    fs::create_dir_all(warm.join("debug/.fingerprint/dep-1")).unwrap();
    fs::write(warm.join("debug/.fingerprint/dep-1/lib-dep"), "ok").unwrap();
    fs::write(
        warm.join(".rustc_info.json"),
        serde_json::json!({"outputs": {"1": {"stdout": "rustc 1.99.1"}}}).to_string(),
    )
    .unwrap();

    HandItem::seed_folder(&tools, &fresh, &CopyWorld);
    assert!(fresh
        .join("target/debug/.fingerprint/dep-1/lib-dep")
        .is_file());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_hand_plan_drops_the_join_note_of_its_item() {
    let world = World::new("note");
    let state = world.tools.join("state");
    Joined::add(&state, "One thing", "the item's whole new text").unwrap();
    let (fake, code, told) = world.answer("L", "the item's whole new text", "");
    assert_eq!((fake.labels.len(), code), (1, 0), "{told}");
    assert_eq!(Joined::of(&state, "One thing"), None);
    assert!(
        fake.tasks[0].contains("the item's whole new text"),
        "{}",
        fake.tasks[0]
    );
}

#[test]
fn an_item_a_runner_is_building_keeps_its_join_note() {
    let world = World::new("notebusy");
    let state = world.tools.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("queue.log"),
        "2026-11-30 10:00 [tools] start: One thing\n",
    )
    .unwrap();
    Joined::add(&state, "One thing", "a part").unwrap();
    let (_, code, _) = world.answer("M", "", "");
    assert_eq!(code, 1);
    assert_eq!(Joined::of(&state, "One thing").as_deref(), Some("a part"));
}

#[test]
fn a_part_that_joins_after_the_plan_reaches_the_ship() {
    let world = World::new("notelate");
    let state = world.tools.join("state");
    Joined::add(&state, "One thing", "old").unwrap();
    world.answer("S", "", "");
    Joined::add(&state, "One thing", "new part").unwrap();
    assert_eq!(
        Joined::close(&state, "One thing").as_deref(),
        Some("new part")
    );
}
