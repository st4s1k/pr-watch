use super::*;
use crate::loops::handholds::HandHolds;
use crate::loops::planfit::PlanFit;
use std::path::PathBuf;

#[derive(Default)]
struct Fake {
    labels: Vec<String>,
    tasks: Vec<String>,
    fails: bool,
}

impl HandWorld for Fake {
    fn say(&mut self, _line: &str) {}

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
}
