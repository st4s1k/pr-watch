use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::waits::{Said, Waits};
use crate::world::World;

const KEY: &str = "orders#42";
const NOW: i64 = 1_000_000;

fn behind_picture() -> Picture {
    let mut picture = Picture::default();
    picture.main_diff.behind_main = true;
    picture
}

fn findings_picture() -> Picture {
    Picture {
        findings: 1,
        ..Picture::default()
    }
}

#[test]
fn clear_moves_wait_held_your_call_to_behind_main() {
    let mut world = World::new("wait-clear-behind");
    world.pr(KEY, Pr::YourCall, behind_picture());
    let said = Said {
        who: "you",
        what: "Run smoke check",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &said, false).unwrap();

    let message = Waits::clear(&mut world.ctx(NOW), KEY, "").unwrap();
    assert_eq!(message, format!("{KEY} waits for nobody now"));
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn clear_moves_wait_held_your_call_to_fixing() {
    let mut world = World::new("wait-clear-fixing");
    world.pr(KEY, Pr::YourCall, findings_picture());
    let said = Said {
        who: "you",
        what: "Run smoke check",
        link: "",
    };
    Waits::set(&mut world.ctx(NOW), KEY, &said, false).unwrap();

    let message = Waits::clear(&mut world.ctx(NOW), KEY, "").unwrap();
    assert_eq!(message, format!("{KEY} waits for nobody now"));
    assert_eq!(world.state(KEY), Pr::Fixing);
}

#[test]
fn clear_leaves_pr_unchanged_when_no_wait_mark_existed() {
    let mut world = World::new("wait-clear-none");
    world.pr(KEY, Pr::YourCall, behind_picture());

    let message = Waits::clear(&mut world.ctx(NOW), KEY, "").unwrap();
    assert_eq!(message, format!("{KEY} had no wait mark"));
    assert_eq!(world.state(KEY), Pr::YourCall);
}
