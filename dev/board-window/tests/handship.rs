use crate::queueworld::{self, git, World};
use crate::shipkit;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::shipenv::ShipEnv;
use prw_dev::ship::shipped::Shipped;
use prw_dev::ship::shipping::Shipping;
use prw_dev::ship::train::{Landed, StackedCar, TrainCar, TrainWorld};
use prw_dev::ship::trainworld::TrainReal;
use prw_dev::ship::world::Real as Ship;
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const SESSION: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls"
[ "$2" = session ] && printf '%s' '{"result":"FAILED fix · no","model":"opus","limitWait":{"seconds":0,"again":""}}' > "$5"
exit 0
"#;

struct Hand {
    w: World,
    work: PathBuf,
    answer: PathBuf,
    calls: PathBuf,
    env: ShipEnv,
}

fn commit(repo: &Path, file: &str, text: &str, subject: &str) -> String {
    let path = repo.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", subject]);
    git(repo, &["rev-parse", "HEAD"])
}

impl Hand {
    fn new(name: &str) -> Hand {
        let w = queueworld::ready(name);
        let work = w.tmp.join("work");
        fs::create_dir_all(&work).unwrap();
        let answer = w.tmp.join("answer");
        let program = w.q.tools.join("board-window/target/release/prw-dev");
        let calls = program.parent().unwrap().join("calls");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, SESSION).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(w.clone.join(".git/info/exclude"), "/dev/board-window/\n").unwrap();
        std::env::set_var("HOME", w.tmp.join("home"));
        std::env::set_var("PATH", "/usr/bin:/bin");
        let env = ShipEnv {
            work: Some(work.clone()),
            home: w.tmp.join("home"),
            coalesce: Some(0),
            ..ShipEnv::default()
        };
        Hand {
            w,
            work,
            answer,
            calls,
            env,
        }
    }

    fn built(&self, file: &str, text: &str, subject: &str) -> String {
        git(&self.w.clone, &["checkout", "-q", "-B", "item", "main"]);
        let sha = commit(&self.w.clone, file, text, subject);
        git(&self.w.clone, &["checkout", "-q", "main"]);
        sha
    }

    fn queue_app(&self, slug: &str, title: &str) {
        queueworld::put(&self.w.q, "queued", "app", slug, title, json!({}), true);
    }

    fn main_moves(&self, file: &str, text: &str) {
        commit(&self.w.clone, file, text, "Main moved");
        git(&self.w.clone, &["push", "-q", "origin", "main"]);
    }

    fn ship(&self, sha: &str, title: &str) -> i32 {
        let answer = self.answer.display().to_string();
        Shipping::run(
            &self.w.q.tools,
            &[sha.into(), answer, title.into()],
            &self.env,
        )
    }

    fn answered(&self) -> String {
        fs::read_to_string(&self.answer).unwrap()
    }

    fn sessions(&self) -> usize {
        let calls = fs::read_to_string(&self.calls).unwrap_or_default();
        calls.matches("run session").count()
    }

    fn left(&self) -> Vec<String> {
        let listed = git(&self.w.clone, &["worktree", "list", "--porcelain"]);
        let mut left: Vec<String> = fs::read_dir(&self.work)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with("hand-"))
            .collect();
        left.extend(
            listed
                .lines()
                .filter(|l| l.contains("/work/hand-"))
                .map(String::from),
        );
        left
    }

    fn lanes_state(&self) -> Vec<String> {
        fs::read_dir(self.w.q.tools.join("state"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| {
                ["lane-", "shipping-", ".release"]
                    .iter()
                    .any(|s| n.starts_with(s))
            })
            .collect()
    }

    fn app_lane_rebasing(&self) -> (PathBuf, PathBuf, PathBuf) {
        let fix = self.work.join("fix");
        let at = fix.display().to_string();
        git(
            &self.w.clone,
            &["worktree", "add", "-q", "--detach", &at, "origin/main"],
        );
        fs::write(fix.join("clash.txt"), "half settled\n").unwrap();
        let going = PathBuf::from(git(&fix, &["rev-parse", "--git-path", "rebase-merge"]));
        fs::create_dir_all(&going).unwrap();
        let flight = self.w.q.tools.join("state/shipping-app.json");
        let record = json!({"titles": ["The lane's item."], "sha": "0123456", "pushed": false});
        fs::write(&flight, record.to_string()).unwrap();
        (fix, flight, going)
    }
}

#[test]
fn a_red_ship_by_hand_ends_with_what_failed_and_touches_no_lane() {
    let h = Hand::new("hand-red");
    let (fix, flight, going) = h.app_lane_rebasing();
    let record = fs::read_to_string(&flight).unwrap();
    let sha = h.built("bad.sh", "if then (\n", "A broken script");
    h.main_moves("other.txt", "other\n");

    assert_eq!(h.ship(&sha, "A broken script."), 1);

    assert_eq!(h.sessions(), 0, "no session on a ship by hand");
    let answer = h.answered();
    assert!(
        answer.starts_with("held: ") && answer.lines().count() == 1,
        "{answer}"
    );
    assert!(
        answer.contains("do not parse (log: ") && answer.contains("/syntax-"),
        "{answer}"
    );
    assert_eq!(fs::read_to_string(&flight).unwrap(), record);
    assert_eq!(
        fs::read_to_string(fix.join("clash.txt")).unwrap(),
        "half settled\n"
    );
    assert!(going.is_dir(), "the lane's rebase goes on");
    assert_eq!(h.left(), Vec::<String>::new());
    let log = queueworld::log(&h.w.q);
    let own: Vec<&str> = log.lines().filter(|l| l.contains("parse")).collect();
    assert!(
        own.len() >= 2 && own.iter().all(|l| l[17..].starts_with("[hand]   ")),
        "{log}"
    );
}

#[test]
fn each_ship_takes_its_lane_from_its_own_settings() {
    let by_hand = Hand::new("hand-own-lane");
    let mut app = Hand::new("app-own-lane");
    app.env.lane = "queue".into();
    app.queue_app("a-broken-script", "A broken script.");
    let broken = |h: &Hand| h.built("bad.sh", "if then (\n", "A broken script");
    let (first, second) = (broken(&by_hand), broken(&app));

    assert_eq!(by_hand.ship(&first, "A broken script."), 1);
    assert_eq!(app.ship(&second, "A broken script."), 2);

    assert!(
        by_hand.answered().starts_with("held: "),
        "{}",
        by_hand.answered()
    );
    assert_eq!(by_hand.sessions(), 0, "no session on a ship by hand");
    assert!(app.sessions() >= 1, "the app lane's fix session");
    assert_eq!(app.answered(), "parked\n");
}

#[test]
fn a_ship_by_hand_that_clashes_names_the_files_and_starts_no_session() {
    let h = Hand::new("hand-clash");
    h.main_moves("a.txt", "the fork's\n");
    let sha = h.built("a.txt", "the item's\n", "The item");
    h.main_moves("a.txt", "main's\n");

    assert_eq!(h.ship(&sha, "The item."), 1);

    assert_eq!(h.sessions(), 0);
    let answer = h.answered();
    assert!(
        answer.starts_with("held: ") && answer.contains("clashes with main in a.txt"),
        "{answer}"
    );
    assert!(!h.work.join("fix").exists(), "the app lane's folder");
    assert_eq!(h.left(), Vec::<String>::new());
    assert_eq!(
        git(&h.w.origin, &["log", "-1", "--format=%s", "main"]),
        "Main moved"
    );
}

#[test]
fn a_clean_ship_by_hand_lands_and_leaves_the_lanes_marks_alone() {
    let h = Hand::new("hand-clean");
    h.queue_app("the-item", "The item.");
    let sha = h.built("item.sh", "echo hi\n", "The item");

    assert_eq!(h.ship(&sha, "The item."), 0);

    assert_eq!(h.answered(), "shipped\n");
    assert_eq!(git(&h.w.origin, &["rev-parse", "main"]), sha);
    assert_eq!(h.lanes_state(), Vec::<String>::new());
    assert_eq!(
        queueworld::files(&h.w.q, "app"),
        ["the-item.json"],
        "the builder marks it done"
    );
    assert_eq!(h.left(), Vec::<String>::new());
}

#[test]
fn a_ship_by_hand_of_words_only_is_held_while_it_has_a_private_word() {
    let h = Hand::new("hand-private-word");
    queueworld::searches_for(&h.w, "zorblax");
    let sha = h.built("docs/x.md", "Zorblax pays\n", "A note");

    assert_eq!(h.ship(&sha, "A note."), 1);

    let answer = h.answered();
    for words in [
        "held: ",
        "(strings; log: ",
        "Private words must leave the commit",
        "run check --no-update strings",
    ] {
        assert!(answer.contains(words), "{words}: {answer}");
    }
    let told = format!("{answer}{}", queueworld::log(&h.w.q));
    assert!(!told.to_lowercase().contains("zorblax"), "{told}");
    assert_ne!(git(&h.w.origin, &["rev-parse", "main"]), sha);

    let clean = h.built("docs/x.md", "Somebody pays\n", "A note");
    assert_eq!(h.ship(&clean, "A note."), 0, "{}", h.answered());
    assert_eq!(git(&h.w.origin, &["rev-parse", "main"]), clean);
}

#[test]
fn a_failed_test_goes_back_to_the_builder_by_its_name_with_no_session() {
    let mut w = shipkit::kit();
    w.changed = vec!["crates/prw/src/lib.rs".into()];
    w.cargos = vec![vec!["test: prw::jobs a_job_fails".into()]];
    let lane = Lane::by_hand("abc1234def");
    assert_eq!(
        shipkit::ship(&mut w, &lane, "abc1234def", "First item."),
        Shipped::Held
    );
    assert!(
        w.prompts.is_empty() && w.steps_of("park").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(
        w.said.last().unwrap(),
        "  back to its builder: Cargo fails on commit abc1234def (test: prw::jobs a_job_fails; log: /t/sessions/cargo-abc1234.log)."
    );
}

#[test]
fn a_new_part_is_told_to_the_builder_once() {
    let mut w = shipkit::kit();
    w.joined = Some("Pass a repeat too.".into());
    let lane = Lane::by_hand("abc1234def");
    assert_eq!(
        shipkit::ship(&mut w, &lane, "abc1234def", "First item."),
        Shipped::Held
    );
    assert!(w.dropped_joined && w.prompts.is_empty());
    assert!(w.said.last().unwrap().ends_with("Pass a repeat too."));
}

#[test]
fn two_ships_by_hand_have_two_folders_and_no_lanes() {
    let (one, two) = (Lane::by_hand("abc1234def"), Lane::by_hand("def5678abc"));
    assert_ne!(one.fix, two.fix);
    let pid = i32::try_from(std::process::id()).unwrap();
    assert_eq!(one.fix, format!("hand-abc1234-{pid}"));
    assert_eq!(Lane::hand_pid(&one.fix), Some(pid));
    for own in [&one.folder, &one.marks, &one.dev] {
        assert_eq!(own, &one.fix, "one name for all it owns");
    }
    for other in ["fix", "bugs-2-fix", "hand-ship-own-folder", "hand-abc1234"] {
        assert_eq!(Lane::hand_pid(other), None, "{other}");
    }
}

#[test]
fn a_train_led_by_a_lane_keeps_no_mark_for_a_car_by_hand() {
    let h = Hand::new("hand-car");
    let sha = h.built("item.txt", "hi\n", "The item");
    let hand = Lane::by_hand(&sha);
    let app = Ship::on_with(
        queueworld::queue_of(&h.w.clone),
        Lane::of("queue", "", "", ""),
        &h.env,
    );
    let train = TrainReal::of(&app);
    let car = TrainCar {
        id: "hand-car".into(),
        lane: hand.env,
        folder: hand.folder,
        sha: sha.clone(),
        title: "The item.".into(),
        titles: vec!["The item.".into()],
        branch: String::new(),
        queued_at: 0,
        pid: 1,
        marks: hand.marks,
        base: String::new(),
    };
    let stacked = [StackedCar {
        car,
        tip: sha.clone(),
    }];
    assert_eq!(train.push_tip(&stacked), Landed::Pushed(sha.clone()));
    train.mark_shipped(&stacked, &sha);
    assert_eq!(h.lanes_state(), Vec::<String>::new());
    let log = queueworld::log(&h.w.q);
    assert!(!log.contains("could not mark"), "{log}");
}

#[test]
fn the_app_lanes_red_ship_still_gets_its_fix_session() {
    let mut h = Hand::new("app-red");
    h.queue_app("a-broken-script", "A broken script.");
    let sha = h.built("bad.sh", "if then (\n", "A broken script");
    h.env.lane = "queue".into();

    assert_eq!(h.ship(&sha, "A broken script."), 2);

    assert!(h.sessions() >= 1, "the app lane's fix session");
    assert_eq!(h.answered(), "parked\n");
    assert_eq!(git(&h.work.join("fix"), &["rev-parse", "HEAD"]), sha);
    assert!(
        queueworld::files(&h.w.q, "app").is_empty()
            && !h.w.q.tools.join("state/shipping-app.json").exists()
            && !queueworld::log(&h.w.q).contains("[hand]")
    );
}

impl Hand {
    fn stopped_rebase_at(&self, sha: &str) -> PathBuf {
        let tree = self.w.tmp.join("stopped");
        let at = tree.display().to_string();
        git(
            &self.w.clone,
            &["worktree", "add", "-q", "--detach", &at, sha],
        );
        let going = PathBuf::from(git(&tree, &["rev-parse", "--git-path", "rebase-merge"]));
        let going = if going.is_absolute() {
            going
        } else {
            tree.join(going)
        };
        fs::create_dir_all(&going).unwrap();
        tree
    }

    fn pushes_and_marks(&self) -> (String, Vec<String>) {
        (
            git(&self.w.origin, &["rev-parse", "main"]),
            queueworld::files(&self.w.q, "app"),
        )
    }
}

#[test]
fn a_ship_by_hand_of_a_commit_main_holds_says_so_and_pushes_nothing() {
    let h = Hand::new("hand-onmain");
    h.main_moves("other.txt", "other\n");
    let sha = git(&h.w.origin, &["rev-parse", "main"]);
    let before = h.pushes_and_marks();

    assert_eq!(h.ship(&sha, "The item."), 1);

    assert_eq!(
        h.answered(),
        format!(
            "held: {sha} is on main already: nothing to ship. A rebase may have stopped; finish it, then ship the new HEAD.\n"
        )
    );
    assert_eq!(h.pushes_and_marks(), before);
    assert_eq!(h.sessions(), 0);
    assert_eq!(h.left(), Vec::<String>::new());
}

#[test]
fn a_ship_by_hand_from_a_stopped_rebase_says_to_finish_it_first() {
    let h = Hand::new("hand-stopped");
    let sha = h.built("item.sh", "echo hi\n", "The item");
    let tree = h.stopped_rebase_at(&sha);
    let before = h.pushes_and_marks();

    assert_eq!(h.ship(&sha, "The item."), 1);

    assert_eq!(
        h.answered(),
        format!(
            "held: a rebase is stopped in {}: finish or abort it, then ship.\n",
            tree.display()
        )
    );
    assert_eq!(h.pushes_and_marks(), before);
}

#[test]
fn a_stopped_rebase_is_named_before_a_commit_main_holds() {
    let h = Hand::new("hand-both");
    h.main_moves("other.txt", "other\n");
    let sha = git(&h.w.origin, &["rev-parse", "main"]);
    let tree = h.stopped_rebase_at(&sha);

    assert_eq!(h.ship(&sha, "The item."), 1);

    assert!(
        h.answered()
            .starts_with(&format!("held: a rebase is stopped in {}", tree.display())),
        "{}",
        h.answered()
    );
}
