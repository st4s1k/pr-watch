use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use proptest::prelude::*;
use proptest::sample::select;
use proptest_state_machine::{prop_state_machine, ReferenceStateMachine, StateMachineTest};
use prw_core::config::Settings;
use prw_core::state::{table_of, State};
use prw_core::table::{Mover, Who};
use prw_store::door::{self, Call};
use prw_store::keep;
use prw_store::pass::{Pass, PassEvent};
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use prw_types::CommitSha;
use serde_json::json;

use crate::engine::{OWNER_BEAT, PASS, PR, RERUN};
use crate::fact::Fact;
use crate::jobs::Job;
use crate::look::Look;
use crate::picture::{Checks, MainDiff, Picture, PrFlags, Review};
use crate::pictures::Pictures;
use crate::pr::{self, Pr};
use crate::request::PullRequest;
use crate::reread::{Reread, World};

const KEY: &str = "acme-orders#171";
const TICKET: &str = "ORD-1";
const NOW: i64 = 1_762_074_000;
const SUM_OF_LIMITS_SECS: i64 = 600 * 60;

static RUN: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hole {
    state: Pr,
    why: &'static str,
    item: &'static str,
}

const OPEN_HOLES: &[Hole] = &[
    Hole {
        state: Pr::InReview,
        why: "session-died-at-limit",
        item: "a-pr-stays-stuck-after-its-session-dies",
    },
    Hole {
        state: Pr::Fixing,
        why: "session-died-at-limit",
        item: "a-pr-stays-stuck-after-its-session-dies",
    },
    Hole {
        state: Pr::ConflictsWithMain,
        why: "session-died-at-limit",
        item: "a-pr-stays-stuck-after-its-session-dies",
    },
    Hole {
        state: Pr::CheckFailing,
        why: "session-died-at-limit",
        item: "a-pr-stays-stuck-after-its-session-dies",
    },
    Hole {
        state: Pr::InReview,
        why: "session-silent-at-limit",
        item: "a-pr-stays-stuck-when-a-live-session-sto",
    },
    Hole {
        state: Pr::Fixing,
        why: "session-silent-at-limit",
        item: "a-pr-stays-stuck-when-a-live-session-sto",
    },
    Hole {
        state: Pr::ConflictsWithMain,
        why: "session-silent-at-limit",
        item: "a-pr-stays-stuck-when-a-live-session-sto",
    },
    Hole {
        state: Pr::CheckFailing,
        why: "session-silent-at-limit",
        item: "a-pr-stays-stuck-when-a-live-session-sto",
    },
    Hole {
        state: Pr::Reworking,
        why: "session-silent-at-limit",
        item: "a-pr-stays-stuck-when-a-live-session-sto",
    },
    Hole {
        state: Pr::InReview,
        why: "pass-blocks-limit",
        item: "a-pr-in-review-stays-stuck-past-its-limi",
    },
    Hole {
        state: Pr::Pushing,
        why: "timer-no-timeout-move",
        item: "a-pr-in-a-timed-app-step-stays-stuck-at",
    },
    Hole {
        state: Pr::BehindMain,
        why: "timer-no-timeout-move",
        item: "a-pr-in-a-timed-app-step-stays-stuck-at",
    },
    Hole {
        state: Pr::Merging,
        why: "timer-no-timeout-move",
        item: "a-pr-in-a-timed-app-step-stays-stuck-at",
    },
    Hole {
        state: Pr::ChecksRunning,
        why: "check-no-timeout",
        item: "a-pr-waiting-on-github-checks-or-teammat",
    },
    Hole {
        state: Pr::WaitsForApproval,
        why: "check-no-timeout",
        item: "a-pr-waiting-on-github-checks-or-teammat",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    ChecksGreen,
    ChecksRed,
    ChecksPending,
    Findings(bool),
    SessionBegins,
    SessionEnds(usize),
    SessionDies,
    SessionSilent,
    HeadMoves,
    BaseBehind(bool),
    Conflicts(bool),
    Approved(bool),
    GithubDown(bool),
    PassQueued,
    PassEnded,
    AppRestart,
    Advance(i64),
}

#[derive(Clone, Debug)]
struct RefState {
    start: Pr,
}

type PrPath = Vec<(Pr, &'static str, Who<'static>)>;

fn non_final_states() -> Vec<Pr> {
    Pr::ALL
        .iter()
        .copied()
        .filter(|state| !state.has_ended())
        .collect()
}

fn shortest_paths() -> HashMap<&'static str, PrPath> {
    let table = pr::table();
    let mut paths: HashMap<&'static str, PrPath> = HashMap::new();
    let mut queue: VecDeque<(Option<Pr>, PrPath)> = VecDeque::new();
    queue.push_back((None, Vec::new()));
    let senders = [Who::Check, Who::App, Who::You, Who::ANY_SESSION];
    while let Some((current, trail)) = queue.pop_front() {
        let from_id = current.map(Pr::id);
        let rows: Vec<_> = if let Some(from) = from_id {
            table.next_from(from).collect()
        } else {
            table.rows.iter().filter(|row| row.from.is_none()).collect()
        };
        for row in rows {
            let Some(next) = Pr::parse(row.to) else {
                continue;
            };
            let next_id = next.id();
            if paths.contains_key(next_id) {
                continue;
            }
            let Some(&who) = senders.iter().find(|who| who.is_among(row.by)) else {
                continue;
            };
            let mut next_trail = trail.clone();
            next_trail.push((next, row.event, who));
            paths.insert(next_id, next_trail.clone());
            queue.push_back((Some(next), next_trail));
        }
    }
    paths
}

fn sha(n: u32) -> CommitSha {
    format!("{n:040x}").parse().unwrap()
}

fn base_picture(head_num: u32) -> Picture {
    Picture {
        key: KEY.into(),
        mine: true,
        ticket: TICKET.parse().ok(),
        head: Some(sha(head_num)),
        base: "main".into(),
        main: "main".into(),
        checks: Checks {
            passed: 2,
            total: 2,
            ..Checks::default()
        },
        ..Picture::default()
    }
}

struct SimWorld {
    path: PathBuf,
    state_dir: StateDir,
    conn: Db,
    reg: Registry,
    now: i64,
    head_seq: u32,
    picture: Picture,
    owner_alive: bool,
    owner_began: bool,
    session_seq: u32,
}

impl SimWorld {
    fn new(name: &str, start: Pr) -> Self {
        let path = std::env::temp_dir().join(format!(
            "prw-pr-proof-{}-{}-{name}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let config = json!({
            "me": "me",
            "auto_review": {"on": true},
            "auto_fix": {"on": true},
            "auto_push": {"on": true},
            "auto_rebase": {"on": true},
            "auto_merge": {"on": true},
        });
        fs::write(state_dir.config(), config.to_string()).unwrap();
        let conn = store::open(Path::new(":memory:")).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        reg.add(table_of::<Pass>());
        let keep = keep::Keep::on(&conn);
        keep.put_switch(KEY, "auto_fix", true).unwrap();
        keep.put_switch(KEY, "auto_push", true).unwrap();
        let mut world = Self {
            path,
            state_dir,
            conn,
            reg,
            now: NOW,
            head_seq: 1,
            picture: base_picture(1),
            owner_alive: false,
            owner_began: false,
            session_seq: 0,
        };
        world.reach(start);
        world.seed_picture_for(start);
        world
    }

    fn reach(&mut self, target: Pr) {
        let paths = shortest_paths();
        let trail = paths
            .get(target.id())
            .unwrap_or_else(|| panic!("no path to {target:?}"));
        for &(next, event, who) in trail {
            let job_kind = Job::kind_in(next);
            Call {
                tbl: PR,
                key: KEY,
                event,
                by: &who.to_string(),
                version: None,
                why: Some("proof"),
                job_kind,
            }
            .send(&mut self.conn, &self.reg, self.now)
            .unwrap_or_else(|err| panic!("failed reaching {target:?} on {event}: {err}"));
        }
        assert_eq!(self.state(), target);
    }

    fn seed_picture_for(&mut self, state: Pr) {
        self.picture = base_picture(self.head_seq);
        match state {
            Pr::Draft => self.picture.flags.draft = true,
            Pr::Fixing => self.picture.findings = 1,
            Pr::ChecksRunning => {
                self.picture.reviews.push(Review {
                    mine: true,
                    head: self.picture.head.clone(),
                    ..Review::default()
                });
                self.picture.checks.pending = 1;
            }
            Pr::WaitsForApproval | Pr::ReadyToMerge | Pr::MergeRefused => {
                self.picture.reviews.push(Review {
                    mine: true,
                    head: self.picture.head.clone(),
                    ..Review::default()
                });
            }
            Pr::Pushing => {
                let _ = keep::Keep::on(&self.conn).put_staged(
                    KEY,
                    &keep::Staged {
                        folder: "/w".into(),
                        head: self.picture.head.clone(),
                        read: None,
                    },
                    self.now,
                );
            }
            Pr::BehindMain => self.picture.main_diff.behind_main = true,
            Pr::ConflictsWithMain => self.picture.main_diff.conflicts = true,
            Pr::CheckFailing => {
                self.picture.checks.failing = 1;
                let _ = keep::Keep::on(&self.conn).note_put(RERUN, KEY, self.picture.head_str());
            }
            Pr::Merging => {
                self.picture.reviews.push(Review {
                    mine: true,
                    head: self.picture.head.clone(),
                    ..Review::default()
                });
                self.picture.reviews.push(Review {
                    by: "teammate".into(),
                    state: "APPROVED".into(),
                    head: self.picture.head.clone(),
                    by_a_person: true,
                    ..Review::default()
                });
                self.picture.merge_facts.review_decision = "APPROVED".into();
            }
            Pr::Reworking => {
                let _ = keep::Keep::on(&self.conn).put_change(KEY, "change asked", self.now);
            }
            Pr::InReview
            | Pr::Staged
            | Pr::YourCall
            | Pr::Held
            | Pr::Stopped
            | Pr::Merged
            | Pr::Closed => {}
        }
        self.save_picture();
    }

    fn save_picture(&self) {
        let json = serde_json::to_string(&self.picture).unwrap();
        keep::Keep::on(&self.conn)
            .put_picture(PR, KEY, self.now, &json)
            .unwrap();
    }

    fn ctx(&mut self) -> crate::engine::Ctx<'_> {
        let settings = Settings::of(&self.state_dir);
        crate::engine::Ctx {
            conn: &mut self.conn,
            state_dir: &self.state_dir,
            reg: &self.reg,
            now: self.now,
            settings: prw_core::config::Settings::of(&self.state_dir),
            auto_work: prw_store::check::AutoWork {
                fix: settings.auto_fix(),
                push: settings.auto_push(),
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: settings.auto_merge(),
                rebase: settings.auto_rebase(),
            },
        }
    }

    fn state(&self) -> Pr {
        let kept = door::Kept::read(&self.conn, PR, KEY).unwrap().unwrap();
        Pr::parse(&kept.state).unwrap()
    }

    fn set_session_row(&mut self, alive: bool) {
        let Some(kind) = self.state().def().owner.session() else {
            return;
        };
        let state_word = if alive { "working" } else { "ended" };
        if alive || !self.owner_began {
            self.session_seq += 1;
            let id = format!("{}-{KEY}-{}", kind.word(), self.session_seq);
            let kept = door::Kept::read(&self.conn, PR, KEY).unwrap().unwrap();
            let job = kept.job;
            let pr_arg = if kind.word() == "build" { "" } else { KEY };
            self.conn
                .write(|tx| {
                    tx.exec(
                        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
                         VALUES (?1, ?2, ?3, ?4, ?5, 'h', '', ?6, ?7, ?6)",
                        store::params![id, kind.word(), TICKET, pr_arg, job, self.now, state_word],
                    )
                })
                .unwrap();
            if alive {
                keep::Keep::on(&self.conn)
                    .note_put(OWNER_BEAT, KEY, &self.now.to_string())
                    .unwrap();
            }
        } else {
            self.conn
                .write(|tx| {
                    tx.exec(
                        "UPDATE sessions SET state = 'ended' WHERE kind = ?1 AND (pr = ?2 OR key = ?3)",
                        store::params![kind.word(), KEY, TICKET],
                    )
                })
                .unwrap();
        }
        self.owner_began = true;
        self.owner_alive = alive;
    }

    fn check_and_reread(&mut self) {
        let pic = self.picture.clone();
        let before = self.state();
        {
            let mut ctx = self.ctx();
            Pictures::of(&[pic]).apply(&mut ctx).unwrap();
        }
        if self.state() != before {
            self.owner_alive = false;
            self.owner_began = false;
        }
        let settings = Settings::of(&self.state_dir);
        let due = {
            let ctx = self.ctx();
            Reread::due(
                ctx.conn,
                ctx.reg,
                PR,
                KEY,
                ctx.auto_work.fix,
                &settings,
                ctx.now,
            )
            .unwrap()
        };
        if let Some((kept, _)) = due {
            let world = World {
                owner_alive: self.owner_alive,
                owner_began: self.owner_began,
                ..World::default()
            };
            let found = {
                let ctx = self.ctx();
                let pr = PullRequest::load(&ctx, KEY).unwrap();
                world.reread(&pr, &ctx).unwrap()
            };
            if let Some(to) = found.to {
                let mut ctx = self.ctx();
                let pr = PullRequest::load(&ctx, KEY).unwrap();
                let _ = pr.enter(&mut ctx, to, Who::App, &found.words).unwrap();
                self.owner_alive = false;
                self.owner_began = false;
            }
            Reread::keep(&mut self.conn, PR, KEY, kept.since, &found.words).unwrap();
        }
    }

    fn apply_event(&mut self, event: Event) {
        match event {
            Event::ChecksGreen => {
                self.picture.checks = Checks {
                    passed: 2,
                    total: 2,
                    failing: 0,
                    pending: 0,
                    ..Checks::default()
                };
            }
            Event::ChecksRed => {
                self.picture.checks = Checks {
                    failing: 1,
                    passed: 0,
                    total: 1,
                    pending: 0,
                    ..Checks::default()
                };
            }
            Event::ChecksPending => {
                self.picture.checks.pending = 1;
                self.picture.checks.failing = 0;
            }
            Event::Findings(on) => {
                self.picture.findings = u32::from(on);
            }
            Event::SessionBegins => self.set_session_row(true),
            Event::SessionEnds(pick) => {
                let state = self.state();
                if let Some(job) = Job::of(state) {
                    let outcomes = job.outcomes();
                    let outcome = outcomes[pick % outcomes.len()];
                    let kept = door::Kept::read(&self.conn, PR, KEY).unwrap().unwrap();
                    if !kept.job.is_empty() {
                        let job_id = kept.job.clone();
                        let mut ctx = self.ctx();
                        let _ = PullRequest::done(&mut ctx, KEY, outcome.word(), &job_id);
                        self.owner_alive = false;
                        self.owner_began = false;
                    }
                }
            }
            Event::SessionDies => {
                if self.state().def().owner.session().is_some() {
                    self.set_session_row(false);
                }
            }
            Event::HeadMoves => {
                self.head_seq += 1;
                self.picture.head = Some(sha(self.head_seq));
                self.picture.checks = Checks::default();
                self.picture.reviews.clear();
                self.picture.merge_facts.review_decision.clear();
            }
            Event::BaseBehind(on) => {
                self.picture.main_diff = MainDiff {
                    behind_main: on,
                    ..self.picture.main_diff
                };
            }
            Event::Conflicts(on) => {
                self.picture.main_diff = MainDiff {
                    conflicts: on,
                    ..self.picture.main_diff
                };
            }
            Event::Approved(on) => {
                if on {
                    self.picture.merge_facts.review_decision = "APPROVED".into();
                    self.picture.reviews.push(Review {
                        by: "teammate".into(),
                        state: "APPROVED".into(),
                        head: self.picture.head.clone(),
                        by_a_person: true,
                        ..Review::default()
                    });
                } else {
                    self.picture.merge_facts.review_decision.clear();
                    self.picture.reviews.retain(|review| !review.by_a_person);
                }
            }
            Event::GithubDown(down) => {
                self.picture.flags = PrFlags {
                    unsure: down,
                    ..self.picture.flags
                };
            }
            Event::PassQueued => {
                let _ = Call {
                    tbl: PASS,
                    key: KEY,
                    event: PassEvent::Queue.as_str(),
                    by: "app",
                    version: None,
                    why: Some("proof"),
                    job_kind: None,
                }
                .send(&mut self.conn, &self.reg, self.now);
            }
            Event::PassEnded => {
                if let Some(Pass::Queued | Pass::Running | Pass::Paused) =
                    Pass::kept(&self.conn, KEY).unwrap()
                {
                    let _ = Call {
                        tbl: PASS,
                        key: KEY,
                        event: PassEvent::Drop.as_str(),
                        by: "app",
                        version: None,
                        why: Some("proof"),
                        job_kind: None,
                    }
                    .send(&mut self.conn, &self.reg, self.now);
                }
            }
            Event::SessionSilent | Event::AppRestart | Event::Advance(_) => {}
        }
        let step_secs = if let Event::Advance(mins) = event {
            mins * 60
        } else {
            60
        };
        self.now += step_secs;
        self.save_picture();
        self.check_and_reread();
    }

    fn drain_no_person(&mut self) {
        let end_at = self.now + SUM_OF_LIMITS_SECS;
        while self.now <= end_at {
            let state = self.state();
            if is_terminal_or_yours(state) {
                return;
            }
            self.now += 5 * 60;
            self.check_and_reread();
        }
    }
}

impl Drop for SimWorld {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn is_terminal_or_yours(state: Pr) -> bool {
    matches!(state.def().mover, Mover::End | Mover::You { .. })
}

fn hole_matches(world: &SimWorld, state: Pr) -> Option<usize> {
    let pass_active = Pass::is_active(&world.conn, KEY).unwrap_or(false);
    let derived = Look::new(
        &world.conn,
        &world.reg,
        &world.state_dir,
        &Settings::of(&world.state_dir),
        world.now,
    )
    .picture(KEY)
    .ok()?;
    let fact = Fact::first(&derived);
    OPEN_HOLES.iter().position(|hole| {
        if hole.state != state {
            return false;
        }
        match hole.why {
            "session-died-at-limit" => world.owner_began && !world.owner_alive,
            "session-silent-at-limit" => world.owner_alive,
            "pass-blocks-limit" => pass_active,
            "timer-no-timeout-move" => !world.owner_alive,
            "check-no-timeout" => {
                if state == Pr::ChecksRunning {
                    matches!(fact, Fact::ChecksRunning | Fact::Unsure)
                } else if state == Pr::WaitsForApproval {
                    matches!(fact, Fact::WaitsForApproval | Fact::Unsure)
                } else {
                    false
                }
            }
            _ => false,
        }
    })
}

struct PrReference;

impl ReferenceStateMachine for PrReference {
    type State = RefState;
    type Transition = Event;

    fn init_state() -> BoxedStrategy<Self::State> {
        select(non_final_states())
            .prop_map(|start| RefState { start })
            .boxed()
    }

    fn transitions(_state: &Self::State) -> BoxedStrategy<Self::Transition> {
        prop_oneof![
            1 => Just(Event::ChecksGreen),
            1 => Just(Event::ChecksRed),
            1 => Just(Event::ChecksPending),
            1 => any::<bool>().prop_map(Event::Findings),
            1 => Just(Event::SessionBegins),
            1 => (0usize..4).prop_map(Event::SessionEnds),
            1 => Just(Event::SessionDies),
            1 => Just(Event::SessionSilent),
            1 => Just(Event::HeadMoves),
            1 => any::<bool>().prop_map(Event::BaseBehind),
            1 => any::<bool>().prop_map(Event::Conflicts),
            1 => any::<bool>().prop_map(Event::Approved),
            1 => any::<bool>().prop_map(Event::GithubDown),
            1 => Just(Event::PassQueued),
            1 => Just(Event::PassEnded),
            1 => Just(Event::AppRestart),
            1 => select(&[5i64, 15, 65, 210][..]).prop_map(Event::Advance),
        ]
        .boxed()
    }

    fn apply(state: Self::State, _transition: &Self::Transition) -> Self::State {
        state
    }
}

struct PrSystem {
    world: SimWorld,
}

impl StateMachineTest for PrSystem {
    type SystemUnderTest = Self;
    type Reference = PrReference;

    fn init_test(
        ref_state: &<Self::Reference as ReferenceStateMachine>::State,
    ) -> Self::SystemUnderTest {
        Self {
            world: SimWorld::new("prop", ref_state.start),
        }
    }

    fn apply(
        mut state: Self::SystemUnderTest,
        _ref_state: &<Self::Reference as ReferenceStateMachine>::State,
        transition: <Self::Reference as ReferenceStateMachine>::Transition,
    ) -> Self::SystemUnderTest {
        state.world.apply_event(transition);
        state
    }

    fn check_invariants(
        _state: &Self::SystemUnderTest,
        _ref_state: &<Self::Reference as ReferenceStateMachine>::State,
    ) {
    }

    fn teardown(
        mut state: Self::SystemUnderTest,
        ref_state: <Self::Reference as ReferenceStateMachine>::State,
    ) {
        state.world.drain_no_person();
        let end_state = state.world.state();
        assert!(
            is_terminal_or_yours(end_state) || hole_matches(&state.world, end_state).is_some(),
            "started at {:?}, ended stuck at {:?} without press (owner_began={}, owner_alive={}, pass_active={}, unsure={}, pending={}, approved={})",
            ref_state.start,
            end_state,
            state.world.owner_began,
            state.world.owner_alive,
            Pass::is_active(&state.world.conn, KEY).unwrap_or(false),
            state.world.picture.flags.unsure,
            state.world.picture.checks_pending(),
            state.world.picture.approved(),
        );
    }
}

prop_state_machine! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn random_events_without_person_press_leave_every_state_within_its_limits(
        sequential 1..=10 => PrSystem
    );
}

#[test]
fn every_non_final_pr_state_has_a_mover_and_valid_table() {
    let table = pr::table();
    table.check().unwrap();
    let non_final = non_final_states();
    assert_eq!(non_final.len(), 17);
    for state in non_final {
        assert!(
            !matches!(state.def().mover, Mover::End),
            "{state:?} must name a mover"
        );
    }
}

#[test]
fn a_dead_session_reaches_its_mover_to_at_its_limit() {
    let session_states = [
        Pr::InReview,
        Pr::Fixing,
        Pr::ConflictsWithMain,
        Pr::CheckFailing,
        Pr::Reworking,
    ];
    for state in session_states {
        let mut world = SimWorld::new(&format!("dead-{}", state.id()), state);
        world.set_session_row(false);
        world.now += 250 * 60;
        world.check_and_reread();
        let Mover::Session { to, .. } = state.def().mover else {
            panic!("{state:?} must have Session mover");
        };
        let end = world.state();
        assert!(
            end.id() == to || hole_matches(&world, end).is_some(),
            "{state:?} with dead session stayed at {end:?} instead of reaching {to} at its limit"
        );
    }
}

#[test]
fn every_non_final_state_leaves_or_hits_a_known_hole() {
    let mut hit = vec![false; OPEN_HOLES.len()];
    let mut uncovered = Vec::new();
    let mut check_end = |label: String, world: &SimWorld| {
        let end = world.state();
        if is_terminal_or_yours(end) {
            return;
        }
        if let Some(idx) = hole_matches(world, end) {
            hit[idx] = true;
        } else {
            uncovered.push(format!("{label} -> {end:?}"));
        }
    };

    for start in non_final_states() {
        let mut idle = SimWorld::new(&format!("idle-{}", start.id()), start);
        idle.drain_no_person();
        check_end(format!("{start:?} idle"), &idle);

        let mut down = SimWorld::new(&format!("down-{}", start.id()), start);
        down.apply_event(Event::GithubDown(true));
        down.drain_no_person();
        check_end(format!("{start:?} github-down"), &down);
    }

    for state in [
        Pr::InReview,
        Pr::Fixing,
        Pr::ConflictsWithMain,
        Pr::CheckFailing,
        Pr::Reworking,
    ] {
        let mut dead = SimWorld::new(&format!("dead-sweep-{}", state.id()), state);
        dead.set_session_row(false);
        dead.drain_no_person();
        check_end(format!("{state:?} dead-session"), &dead);

        let mut silent = SimWorld::new(&format!("silent-sweep-{}", state.id()), state);
        silent.set_session_row(true);
        silent.drain_no_person();
        check_end(format!("{state:?} silent-live"), &silent);
    }

    let mut pass_stuck = SimWorld::new("pass-stuck", Pr::InReview);
    pass_stuck.apply_event(Event::PassQueued);
    pass_stuck.drain_no_person();
    check_end("InReview pass-stuck".into(), &pass_stuck);

    assert!(
        uncovered.is_empty(),
        "uncovered holes:\n{}",
        uncovered.join("\n")
    );
    let stale: Vec<_> = OPEN_HOLES
        .iter()
        .enumerate()
        .filter(|(i, _)| !hit[*i])
        .map(|(_, h)| format!("{:?}:{} ({})", h.state, h.why, h.item))
        .collect();
    assert!(stale.is_empty(), "stale OPEN_HOLES entries: {stale:?}");
}
