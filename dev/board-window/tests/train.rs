use crate::queueworld;
use prw_dev::program::Program;
use prw_dev::ship::cargo::Checks;
use prw_dev::ship::flight::Flight;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::train::{
    MergeTrain, StackedCar, TrainCar, TrainCheck, TrainLog, TrainResult, TrainWorld, COALESCE_SECS,
};
use prw_dev::ship::trainworld::TrainReal;
use prw_dev::ship::world::Real as Ship;
use prw_dev::ship::{Git, ShipRelease};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn car(id: &str, lane: &str, folder: &str, sha: &str, queued_at: i64) -> TrainCar {
    TrainCar {
        id: id.to_string(),
        lane: lane.to_string(),
        folder: folder.to_string(),
        sha: sha.to_string(),
        title: format!("Title {id}"),
        titles: vec![format!("Title {id}")],
        branch: if lane == "tools" {
            format!("tools/{id}")
        } else {
            String::new()
        },
        queued_at,
        pid: 42,
        marks: String::new(),
        base: String::new(),
    }
}

struct FakeTrain {
    queue: RefCell<Vec<TrainCar>>,
    results: RefCell<BTreeMap<String, TrainResult>>,
    lead_taken: Cell<bool>,
    now: Cell<i64>,
    stopped: bool,
    slept: RefCell<Vec<u64>>,
    said: RefCell<Vec<String>>,
    sleep_results: RefCell<Vec<Option<(String, TrainResult)>>>,
    checked_tips: RefCell<Vec<Vec<String>>>,
    pushed: RefCell<Vec<Vec<String>>>,
    shipped: RefCell<Vec<(String, String)>>,
    failing_cars: BTreeSet<String>,
    conflict_cars: BTreeSet<String>,
    drop_on_enqueue: Cell<bool>,
    drop_results: bool,
    no_ci: bool,
    push_sha: String,
    main_head: String,
}

impl FakeTrain {
    fn new(now: i64) -> Self {
        Self {
            queue: RefCell::new(vec![]),
            results: RefCell::new(BTreeMap::new()),
            lead_taken: Cell::new(false),
            now: Cell::new(now),
            stopped: false,
            slept: RefCell::new(vec![]),
            said: RefCell::new(vec![]),
            sleep_results: RefCell::new(vec![]),
            checked_tips: RefCell::new(vec![]),
            pushed: RefCell::new(vec![]),
            shipped: RefCell::new(vec![]),
            failing_cars: BTreeSet::new(),
            conflict_cars: BTreeSet::new(),
            drop_on_enqueue: Cell::new(false),
            drop_results: false,
            no_ci: false,
            push_sha: "pushed999".to_string(),
            main_head: "main000".to_string(),
        }
    }
}

impl TrainWorld for FakeTrain {
    fn enqueue(&self, car: &TrainCar) {
        if self.drop_on_enqueue.replace(false) {
            return;
        }
        self.queue.borrow_mut().push(car.clone());
    }
    fn dequeue_batch(&self, max: usize) -> Vec<TrainCar> {
        let mut q = self.queue.borrow_mut();
        let take = max.min(q.len());
        q.drain(..take).collect()
    }
    fn try_lead(&self) -> bool {
        if self.lead_taken.get() {
            false
        } else {
            self.lead_taken.set(true);
            true
        }
    }
    fn release_lead(&self) {
        self.lead_taken.set(false);
    }
    fn write_result(&self, id: &str, result: &TrainResult) {
        if self.drop_results {
            return;
        }
        self.results
            .borrow_mut()
            .insert(id.to_string(), result.clone());
    }
    fn read_result(&self, id: &str) -> Option<TrainResult> {
        self.results.borrow().get(id).cloned()
    }
    fn fetch_main(&self) -> String {
        self.main_head.clone()
    }
    fn stack_car(&self, base: &str, car: &TrainCar) -> Option<String> {
        if self.conflict_cars.contains(&car.id) {
            None
        } else {
            Some(format!("{base}+{}", car.sha))
        }
    }
    fn check_tip(&self, stacked: &[StackedCar]) -> TrainCheck {
        let ids: Vec<String> = stacked.iter().map(|s| s.car.id.clone()).collect();
        self.checked_tips.borrow_mut().push(ids.clone());
        if self.no_ci {
            TrainCheck::NoCi
        } else if ids.iter().any(|id| self.failing_cars.contains(id)) {
            TrainCheck::Red {
                bad: vec!["clippy".to_string()],
                log: "/t/train.log".to_string(),
                checks: Checks {
                    app: true,
                    ..Checks::default()
                },
            }
        } else {
            TrainCheck::Green
        }
    }
    fn push_tip(&self, stacked: &[StackedCar]) -> Option<String> {
        self.pushed
            .borrow_mut()
            .push(stacked.iter().map(|s| s.car.id.clone()).collect());
        (!self.push_sha.is_empty()).then(|| self.push_sha.clone())
    }
    fn mark_shipped(&self, stacked: &[StackedCar], sha: &str) {
        let mut s = self.shipped.borrow_mut();
        for item in stacked {
            s.push((item.car.folder.clone(), sha.to_string()));
        }
    }
    fn sleep(&self, seconds: u64) {
        self.slept.borrow_mut().push(seconds);
        self.now
            .set(self.now.get() + i64::try_from(seconds).unwrap_or(0));
        let mut pending = self.sleep_results.borrow_mut();
        if !pending.is_empty() {
            if let Some((id, res)) = pending.remove(0) {
                self.results.borrow_mut().insert(id, res);
            }
        }
    }
    fn now(&self) -> i64 {
        self.now.get()
    }
    fn stopped(&self) -> bool {
        self.stopped
    }
}

impl TrainLog for FakeTrain {
    fn say(&self, line: &str) {
        self.said.borrow_mut().push(line.to_string());
    }
}

#[test]
fn coalesces_cross_lane_commits_into_one_check_and_marks_all_done_on_green() {
    let w = FakeTrain::new(1_000);
    w.enqueue(&car("c1", "", "app", "sha1", 1_000));
    w.enqueue(&car("c2", "bugs", "bugs", "sha2", 1_010));
    let res = MergeTrain::join(&w, &car("c3", "tools", "tools", "sha3", 1_020));
    assert_eq!(
        res,
        TrainResult::Shipped {
            sha: "pushed999".into()
        }
    );
    assert!(w.now.get() >= 1_000 + i64::try_from(COALESCE_SECS).unwrap());
    assert_eq!(w.checked_tips.borrow().as_slice(), [["c1", "c2", "c3"]]);
    assert_eq!(w.pushed.borrow().as_slice(), [["c1", "c2", "c3"]]);
    assert_eq!(
        w.shipped.borrow().as_slice(),
        [
            ("app".into(), "pushed999".into()),
            ("bugs".into(), "pushed999".into()),
            ("tools".into(), "pushed999".into()),
        ]
    );
    for id in ["c1", "c2", "c3"] {
        assert_eq!(
            w.read_result(id),
            Some(TrainResult::Shipped {
                sha: "pushed999".into()
            })
        );
    }
    assert!(!w.lead_taken.get());
}

#[test]
fn dispatches_early_when_batch_reaches_six_commits() {
    let w = FakeTrain::new(5_000);
    for (i, (lane, folder)) in [
        ("", "app"),
        ("bugs", "bugs"),
        ("refactor", "refactor"),
        ("testfix", "tests"),
        ("tools", "tools"),
    ]
    .into_iter()
    .enumerate()
    {
        w.enqueue(&car(
            &format!("c{i}"),
            lane,
            folder,
            &format!("s{i}"),
            5_000,
        ));
    }
    let res = MergeTrain::join(&w, &car("c5", "", "app", "s5", 5_000));
    assert_eq!(
        res,
        TrainResult::Shipped {
            sha: "pushed999".into()
        }
    );
    assert!(w.slept.borrow().is_empty(), "full batch skips 2-min wait");
    assert_eq!(
        w.checked_tips.borrow().as_slice(),
        [["c0", "c1", "c2", "c3", "c4", "c5"]]
    );
    assert_eq!(
        w.pushed.borrow().as_slice(),
        [["c0", "c1", "c2", "c3", "c4", "c5"]]
    );
}

#[test]
fn bisects_out_single_failing_commit_and_pushes_remaining_cars() {
    let mut w = FakeTrain::new(1_000);
    w.failing_cars.insert("c2".into());
    let cars = vec![
        car("c0", "", "app", "s0", 1_000),
        car("c1", "bugs", "bugs", "s1", 1_001),
        car("c2", "refactor", "refactor", "s2", 1_002),
        car("c3", "tools", "tools", "s3", 1_003),
    ];
    MergeTrain::process_batch(&w, cars);
    assert!(
        w.checked_tips.borrow().len() <= 4,
        "checks: {:?}",
        w.checked_tips.borrow()
    );
    assert!(matches!(
        w.read_result("c2"),
        Some(TrainResult::Failed { ref sha, .. }) if sha == "s2"
    ));
    assert_eq!(w.pushed.borrow().as_slice(), [["c0", "c1", "c3"]]);
    assert_eq!(
        w.shipped.borrow().as_slice(),
        [
            ("app".into(), "pushed999".into()),
            ("bugs".into(), "pushed999".into()),
            ("tools".into(), "pushed999".into()),
        ]
    );
    for id in ["c0", "c1", "c3"] {
        assert_eq!(
            w.read_result(id),
            Some(TrainResult::Shipped {
                sha: "pushed999".into()
            })
        );
    }
}

#[test]
fn two_cars_with_second_bad_pushes_first_without_rechecking() {
    let mut w = FakeTrain::new(1_000);
    w.failing_cars.insert("bad".into());
    MergeTrain::process_batch(
        &w,
        vec![
            car("good", "bugs", "bugs", "sg", 1_000),
            car("bad", "tools", "tools", "sb", 1_001),
        ],
    );
    assert_eq!(
        w.checked_tips.borrow().as_slice(),
        [vec!["good", "bad"], vec!["good"]]
    );
    assert!(matches!(
        w.read_result("bad"),
        Some(TrainResult::Failed { ref sha, .. }) if sha == "sb"
    ));
    assert_eq!(w.pushed.borrow().as_slice(), [["good"]]);
    assert_eq!(
        w.read_result("good"),
        Some(TrainResult::Shipped {
            sha: "pushed999".into()
        })
    );
}

#[test]
fn conflicting_car_is_ejected_without_blocking_other_cars() {
    let mut w = FakeTrain::new(1_000);
    w.conflict_cars.insert("c1".into());
    MergeTrain::process_batch(
        &w,
        vec![
            car("c0", "", "app", "s0", 1_000),
            car("c1", "bugs", "bugs", "s1", 1_001),
            car("c2", "tools", "tools", "s2", 1_002),
        ],
    );
    assert!(matches!(
        w.read_result("c1"),
        Some(TrainResult::Conflict { .. })
    ));
    assert_eq!(w.checked_tips.borrow().as_slice(), [["c0", "c2"]]);
    assert_eq!(w.pushed.borrow().as_slice(), [["c0", "c2"]]);
    assert_eq!(
        w.shipped.borrow().as_slice(),
        [
            ("app".into(), "pushed999".into()),
            ("tools".into(), "pushed999".into()),
        ]
    );
}

#[test]
fn a_train_without_ci_sends_every_car_back_and_frees_the_lead() {
    let mut w = FakeTrain::new(1_000);
    w.no_ci = true;
    w.enqueue(&car("c1", "", "app", "s1", 1_000));
    let res = MergeTrain::join(&w, &car("c2", "bugs", "bugs", "s2", 1_001));
    assert_eq!(res, TrainResult::NoCi);
    assert_eq!(w.read_result("c1"), Some(TrainResult::NoCi));
    assert!(w.pushed.borrow().is_empty());
    assert!(!w.lead_taken.get());
}

#[test]
fn a_failed_push_hands_a_lone_car_its_checked_tip() {
    let mut w = FakeTrain::new(1_000);
    w.push_sha = String::new();
    let res = MergeTrain::join(&w, &car("c1", "", "app", "s1", 1_000));
    assert!(
        matches!(&res, TrainResult::Conflict { tip: Some(tip), .. } if tip == "main000+s1"),
        "{res:?}"
    );
}

#[test]
fn release_bump_takes_biggest_across_mixed_lanes() {
    assert_eq!(MergeTrain::release_bump(&["bugs", "", "tools"]), "minor");
    assert_eq!(MergeTrain::release_bump(&["bugs", "tools"]), "patch");
    assert_eq!(MergeTrain::release_bump(&["tools", "testfix"]), "");
}

#[test]
fn follower_recovers_without_spinning_when_leader_dies_mid_batch() {
    let w = FakeTrain::new(1_000);
    w.drop_on_enqueue.set(true);
    let res = MergeTrain::join(&w, &car("lost", "", "app", "slost", 1_000));
    assert_eq!(
        res,
        TrainResult::Shipped {
            sha: "pushed999".into()
        }
    );
    assert_eq!(w.checked_tips.borrow().as_slice(), [["lost"]]);
    assert_eq!(w.pushed.borrow().as_slice(), [["lost"]]);

    let mut broken = FakeTrain::new(1_000);
    broken.drop_on_enqueue.set(true);
    broken.drop_results = true;
    let res = MergeTrain::join(&broken, &car("broken", "", "app", "sbroken", 1_000));
    assert!(matches!(res, TrainResult::Conflict { .. }), "{res:?}");
    assert_eq!(broken.checked_tips.borrow().as_slice(), [["broken"]]);
}

fn real_car(lane: &str, folder: &str, sha: &str, title: &str, marks: &str, base: &str) -> TrainCar {
    TrainCar {
        id: format!("{folder}-1-{}", &sha[..7]),
        lane: lane.to_string(),
        folder: folder.to_string(),
        sha: sha.to_string(),
        title: title.to_string(),
        titles: vec![title.to_string()],
        branch: String::new(),
        queued_at: 1_000,
        pid: 1,
        marks: marks.to_string(),
        base: base.to_string(),
    }
}

fn commit_file(repo: &Path, path: &str, text: &str, subject: &str) -> String {
    let full = repo.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(&full, text).unwrap();
    queueworld::git(repo, &["add", path]);
    queueworld::git(repo, &["commit", "-q", "-m", subject]);
    queueworld::git(repo, &["rev-parse", "HEAD"])
}

fn read_mark(state: &Path, file: &str) -> String {
    let text = fs::read_to_string(state.join(file)).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    v["shipped"].as_str().unwrap().trim().to_string()
}

#[test]
fn real_train_marks_multi_car_shipped_updates_all_lane_marks_and_preserves_failed_queue_done() {
    let w = queueworld::ready("train-mark-shipped");
    queueworld::put(&w.q, "queued", "app", "a1", "App item.", json!({}), false);
    queueworld::put(&w.q, "queued", "bugs", "b1", "Bug item.", json!({}), true);

    let wt_app = w.tmp.join("wt-app");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt_app.to_str().unwrap(),
            "origin/main",
        ],
    );
    let c1 = commit_file(&wt_app, "app.txt", "app\n", "App item. Does app.");
    let wt_bugs = w.tmp.join("wt-bugs");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt_bugs.to_str().unwrap(),
            "origin/main",
        ],
    );
    let c2 = commit_file(&wt_bugs, "bugs.txt", "bug\n", "Bug item. Fixes bug.");

    let mut ship = Ship::on(queueworld::queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    Flight::note_ship(&ship, &ship, "app", &c1, "App item.", None);
    Flight::note_ship(&ship, &ship, "bugs", &c2, "Bug item.", None);

    let train = TrainReal::of(&ship);
    let base = train.fetch_main();
    let car1 = real_car("", "app", &c1, "App item.", "", &base);
    let tip1 = train.stack_car(&base, &car1).unwrap();
    let car2 = real_car("bugs", "bugs", &c2, "Bug item.", "bugs", &base);
    let tip2 = train.stack_car(&tip1, &car2).unwrap();
    let stacked = vec![
        StackedCar {
            car: car1,
            tip: tip1,
        },
        StackedCar {
            car: car2,
            tip: tip2,
        },
    ];
    let pushed = train.push_tip(&stacked).expect("push_tip succeeds");
    let state = w.clone.join("dev/state");
    assert_eq!(read_mark(&state, "lane-queue.json"), pushed);
    assert_eq!(read_mark(&state, "lane-bugs.json"), pushed);
    assert!(ship.flight("app").unwrap().pushed);
    assert_eq!(ship.flight("app").unwrap().sha, pushed);
    assert!(ship.flight("bugs").unwrap().pushed);
    assert_eq!(ship.flight("bugs").unwrap().sha, pushed);

    let hook = w.origin.join("hooks/pre-receive");
    fs::write(
        &hook,
        "#!/bin/sh\nwhile read old new ref; do\n  if git diff-tree --no-commit-id --name-only -r \"$new\" | grep -q \"done/bugs/\"; then\n    exit 1\n  fi\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();

    train.mark_shipped(&stacked, &pushed);
    assert!(ship.flight("app").is_none());
    let bugs_flight = ship.flight("bugs").expect("failed queue_done keeps flight");
    assert!(bugs_flight.pushed);
    assert_eq!(bugs_flight.sha, pushed);
    assert_eq!(bugs_flight.titles, ["Bug item."]);
}

#[test]
fn real_train_tools_checks_uses_live_prw_dev_without_cargo_build() {
    let w = queueworld::ready("train-tools-nocar");
    let ran_log = w.tmp.join("live-tools-check.log");
    let live_bin = Program::of(&w.q.tools);
    fs::create_dir_all(live_bin.parent().unwrap()).unwrap();
    fs::write(
        &live_bin,
        format!(
            "#!/bin/sh\necho \"$*\" >> \"{}\"\necho \"ALL BOARD CHECKS PASSED (fake)\"\n",
            ran_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&live_bin, fs::Permissions::from_mode(0o755)).unwrap();

    let wt = w.tmp.join("wt-tools");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "tools/doc-edit",
            wt.to_str().unwrap(),
            "origin/main",
        ],
    );
    let sha = commit_file(&wt, "dev/work.md", "# Updated\n", "Update work.md");

    let mut ship = Ship::on(
        queueworld::queue_of(&w.clone),
        Lane::of("tools", "", "", ""),
    );
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let train = TrainReal::of(&ship);
    let base = train.fetch_main();
    let mut car = real_car("tools", "tools", &sha, "Update work", "tools", &base);
    car.branch = "tools/doc-edit".to_string();
    let tip = train.stack_car(&base, &car).unwrap();
    let check = train.check_tip(&[StackedCar { car, tip }]);
    assert_eq!(check, TrainCheck::Green);
    let ran = fs::read_to_string(&ran_log).unwrap_or_default();
    assert!(
        ran.contains("run check --no-update tests types plugin readers strings"),
        "{ran}"
    );
    assert!(!ship.work.join("train/dev/board-window/target").exists());
}

#[test]
fn real_train_stacks_dependent_cars_across_bisect_ejection_and_main_move() {
    let w = queueworld::ready("train-stacked-cars");
    let m0 = queueworld::git(&w.clone, &["rev-parse", "origin/main"]);

    let wt = w.tmp.join("wt-stack");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt.to_str().unwrap(),
            "origin/main",
        ],
    );
    let c1 = commit_file(&wt, "bad.txt", "bad1\n", "Bad one");
    let c2 = commit_file(&wt, "good.txt", "good2\n", "Good two");
    queueworld::git(&wt, &["checkout", "-q", "--detach", &c1]);
    let c3 = commit_file(&wt, "bad.txt", "bad1\nbad3\n", "Depends on bad");

    let mut ship = Ship::on(queueworld::queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;

    let train = TrainReal::of(&ship);
    let car1 = real_car("", "app", &c1, "Bad one", "", &m0);
    let car2 = real_car("", "app", &c2, "Good two", "", &m0);
    let car3 = real_car("", "app", &c3, "Depends on bad", "", &m0);
    train.enqueue(&car1);
    train.enqueue(&car2);
    train.enqueue(&car3);
    let _ = train.dequeue_batch(3);

    let tip_without_c1 = train
        .stack_car(&m0, &car2)
        .expect("independent car2 stacks");
    let tree_files = queueworld::git(&w.clone, &["ls-tree", "-r", "--name-only", &tip_without_c1]);
    assert!(tree_files.lines().any(|f| f == "good.txt"), "{tree_files}");
    assert!(!tree_files.lines().any(|f| f == "bad.txt"), "{tree_files}");
    assert!(!ship.is_ancestor(&c1, &tip_without_c1));
    assert!(
        train.stack_car(&m0, &car3).is_none(),
        "dependent car3 must conflict instead of dragging c1"
    );

    let train2 = TrainReal::of(&ship);
    let base = train2.fetch_main();
    let t1 = train2.stack_car(&base, &car1).unwrap();
    let t2 = train2.stack_car(&t1, &car2).unwrap();
    let stacked = vec![
        StackedCar { car: car1, tip: t1 },
        StackedCar { car: car2, tip: t2 },
    ];
    let other = queueworld::second(&w);
    let m1 = commit_file(&other.branch.repo, "other.txt", "other\n", "Main moved");
    queueworld::git(&other.branch.repo, &["push", "-q", "origin", "HEAD:main"]);

    let pushed = train2
        .push_tip(&stacked)
        .expect("restack after main moved must succeed");
    let origin_main = queueworld::git(&w.origin, &["rev-parse", "main"]);
    assert_eq!(pushed, origin_main);
    let files_on_main = queueworld::git(&w.origin, &["ls-tree", "-r", "--name-only", "main"]);
    for expected in ["other.txt", "bad.txt", "good.txt"] {
        assert!(
            files_on_main.lines().any(|f| f == expected),
            "missing {expected} in {files_on_main}"
        );
    }
    let count = queueworld::git(&w.origin, &["rev-list", "--count", &format!("{m1}..main")]);
    assert_eq!(count, "2");
}

#[test]
fn join_logs_train_wait_once_when_lead_is_held() {
    let w = FakeTrain::new(1_000);
    w.lead_taken.set(true);
    w.sleep_results.borrow_mut().extend([
        None,
        Some((
            "c1".to_string(),
            TrainResult::Shipped {
                sha: "pushed999".to_string(),
            },
        )),
    ]);
    let res = MergeTrain::join(&w, &car("c1", "bugs", "bugs", "sha1234567", 1_000));
    assert_eq!(
        res,
        TrainResult::Shipped {
            sha: "pushed999".to_string()
        }
    );
    assert_eq!(w.slept.borrow().len(), 2);
    assert_eq!(
        w.said.borrow().as_slice(),
        ["  sha1234 waits for the merge train"]
    );
}

#[test]
fn merge_train_records_wait_train_child_spans_under_ship() {
    let follower = FakeTrain::new(1_000);
    follower.lead_taken.set(true);
    follower.sleep_results.borrow_mut().extend([
        None,
        Some((
            "c1".to_string(),
            TrainResult::Shipped {
                sha: "pushed999".to_string(),
            },
        )),
    ]);
    let (res, lines) = crate::common::traced("train-lead-span", || {
        let ship = tracing::info_span!(target: "prw_test", "ship", item = "Train item");
        ship.in_scope(|| {
            MergeTrain::join(&follower, &car("c1", "bugs", "bugs", "sha1234567", 1_000))
        })
    });
    assert_eq!(
        res,
        TrainResult::Shipped {
            sha: "pushed999".to_string()
        }
    );
    let [wait, ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!((wait.name.as_str(), ship.name.as_str()), ("wait", "ship"));
    assert_eq!(wait.parent.as_ref(), Some(&ship.id));
    assert_eq!(wait.fields["for"], "train");
    assert_eq!(wait.fields["what"], "lead");
    assert_eq!(wait.fields["item"], "Train item");

    let leader = FakeTrain::new(1_000);
    let (res, lines) = crate::common::traced("train-coalesce-span", || {
        let ship = tracing::info_span!(target: "prw_test", "ship", item = "Coalesce item");
        ship.in_scope(|| MergeTrain::join(&leader, &car("c2", "bugs", "bugs", "sha7654321", 1_000)))
    });
    assert_eq!(
        res,
        TrainResult::Shipped {
            sha: "pushed999".to_string()
        }
    );
    let [wait, ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!((wait.name.as_str(), ship.name.as_str()), ("wait", "ship"));
    assert_eq!(wait.parent.as_ref(), Some(&ship.id));
    assert_eq!(wait.fields["for"], "train");
    assert_eq!(wait.fields["what"], "coalesce");
    assert_eq!(wait.fields["item"], "Coalesce item");
}

#[test]
fn real_train_stack_car_auto_merges_changelog() {
    let w = queueworld::ready("train-stack-changelog");
    let attrs = w.q.tools.join("runner/changelog.attributes");
    fs::create_dir_all(attrs.parent().unwrap()).unwrap();
    fs::write(&attrs, "CHANGELOG.md merge=changelog\n").unwrap();
    let live_bin = Program::of(&w.q.tools);
    fs::create_dir_all(live_bin.parent().unwrap()).unwrap();
    fs::write(
        &live_bin,
        "#!/bin/sh\nif [ \"$2\" = \"changelog-merge\" ]; then\n  cat \"$5\" >> \"$4\"\n  exit 0\nfi\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&live_bin, fs::Permissions::from_mode(0o755)).unwrap();

    let other = queueworld::second(&w);
    let base_sha = commit_file(
        &other.branch.repo,
        "CHANGELOG.md",
        "## Unreleased\n",
        "Seed changelog",
    );
    queueworld::git(&other.branch.repo, &["push", "-q", "origin", "HEAD:main"]);
    queueworld::git(&w.clone, &["fetch", "-q", "origin"]);

    let wt1 = w.tmp.join("wt-cl1");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt1.to_str().unwrap(),
            &base_sha,
        ],
    );
    let c1 = commit_file(
        &wt1,
        "CHANGELOG.md",
        "## Unreleased\n- First entry\n",
        "First entry",
    );

    let wt2 = w.tmp.join("wt-cl2");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt2.to_str().unwrap(),
            &base_sha,
        ],
    );
    let c2 = commit_file(
        &wt2,
        "CHANGELOG.md",
        "## Unreleased\n- Second entry\n",
        "Second entry",
    );

    let mut ship = Ship::on(queueworld::queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let train = TrainReal::of(&ship);
    let base = train.fetch_main();
    let car1 = real_car("", "app", &c1, "First entry", "", &base);
    let tip1 = train.stack_car(&base, &car1).expect("car1 stacks");
    let car2 = real_car("bugs", "bugs", &c2, "Second entry", "bugs", &base);
    let tip2 = train
        .stack_car(&tip1, &car2)
        .expect("car2 auto-merges CHANGELOG.md via Clash::drivers");
    let merged = queueworld::git(&w.clone, &["show", &format!("{tip2}:CHANGELOG.md")]);
    assert!(merged.contains("- First entry"), "{merged}");
    assert!(merged.contains("- Second entry"), "{merged}");
}

#[test]
fn real_train_push_tip_restacks_under_the_landing_lock_and_not_the_ship_lock() {
    let w = queueworld::ready("train-restack-unlock");
    let attrs = w.q.tools.join("runner/changelog.attributes");
    fs::create_dir_all(attrs.parent().unwrap()).unwrap();
    fs::write(&attrs, "CHANGELOG.md merge=changelog\n").unwrap();
    let state = w.clone.join("dev/state");
    let lock_log = w.tmp.join("restack-lock.log");
    let live_bin = Program::of(&w.q.tools);
    fs::create_dir_all(live_bin.parent().unwrap()).unwrap();
    fs::write(
        &live_bin,
        format!(
            "#!/bin/sh\nif [ \"$2\" = \"changelog-merge\" ]; then\n  for lock in ship landing; do [ -d \"{}/.$lock.lock\" ] && echo $lock >> \"{}\"; done\n  cat \"$5\" >> \"$4\"\n  exit 0\nfi\nexit 1\n",
            state.display(),
            lock_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&live_bin, fs::Permissions::from_mode(0o755)).unwrap();

    let other = queueworld::second(&w);
    let base_sha = commit_file(
        &other.branch.repo,
        "CHANGELOG.md",
        "## Unreleased\n",
        "Seed changelog",
    );
    queueworld::git(&other.branch.repo, &["push", "-q", "origin", "HEAD:main"]);
    queueworld::git(&w.clone, &["fetch", "-q", "origin"]);

    let wt = w.tmp.join("wt-restack");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt.to_str().unwrap(),
            &base_sha,
        ],
    );
    let c1 = commit_file(
        &wt,
        "CHANGELOG.md",
        "## Unreleased\n- Car entry\n",
        "Car entry",
    );

    let mut ship = Ship::on(queueworld::queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let train = TrainReal::of(&ship);
    let base = train.fetch_main();
    let car1 = real_car("", "app", &c1, "Car entry", "", &base);
    let tip1 = train.stack_car(&base, &car1).expect("car1 stacks");
    let stacked = vec![StackedCar {
        car: car1,
        tip: tip1,
    }];

    commit_file(
        &other.branch.repo,
        "CHANGELOG.md",
        "## Unreleased\n- Main moved entry\n",
        "Main moved",
    );
    queueworld::git(&other.branch.repo, &["push", "-q", "origin", "HEAD:main"]);

    let pushed = train
        .push_tip(&stacked)
        .expect("push_tip restacks and pushes");
    assert_eq!(pushed, queueworld::git(&w.origin, &["rev-parse", "main"]));
    let seen = fs::read_to_string(&lock_log).unwrap_or_default();
    assert_eq!(seen.trim(), "landing");
    assert!(!state.join(".landing.lock").exists());
}

#[test]
fn real_train_check_tip_keeps_ci_checked_after_clean_replay() {
    let w = queueworld::ready("train-ci-replay");
    let base = queueworld::git(&w.clone, &["rev-parse", "origin/main"]);

    let wt = w.tmp.join("wt-ci");
    queueworld::git(
        &w.clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt.to_str().unwrap(),
            &base,
        ],
    );
    let c1 = commit_file(&wt, "crates/core/src/a.rs", "pub fn a() {}\n", "Add a");
    let tree = queueworld::git(&w.clone, &["rev-parse", &format!("{c1}^{{tree}}")]);
    let mark = queueworld::git(
        &w.clone,
        &[
            "commit-tree",
            &tree,
            "-p",
            &c1,
            "-m",
            &format!("CHECKED {tree}\nREADY"),
        ],
    );
    queueworld::git(
        &w.clone,
        &[
            "update-ref",
            &format!("refs/ci-checked/{}", &c1[..7]),
            &mark,
        ],
    );

    let other = queueworld::second(&w);
    commit_file(&other.branch.repo, "docs/note.md", "# Note\n", "Docs move");
    queueworld::git(&other.branch.repo, &["push", "-q", "origin", "HEAD:main"]);

    let mut ship = Ship::on(queueworld::queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let train = TrainReal::of(&ship);
    let moved_main = train.fetch_main();
    let car1 = real_car("", "app", &c1, "Add a", "", &base);
    let tip1 = train
        .stack_car(&moved_main, &car1)
        .expect("replays onto moved main");
    assert_ne!(tip1, c1);
    let check = train.check_tip(&[StackedCar {
        car: car1,
        tip: tip1,
    }]);
    assert_eq!(check, TrainCheck::Green);
}
