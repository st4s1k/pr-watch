use super::*;
use crate::lock::Lock;
use crate::rules::pass::ByHand;
use crate::runs::Runs;
use prw_core::session::Kind;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::pass::Pass;
use prw_store::registry::Registry;
use prw_store::store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static RUN: AtomicU32 = AtomicU32::new(0);

const PR_KEY: &str = "orders#201";
const SESSION_ID: &str = "orders-201-review";
const BEGAN: i64 = 1_000_000;

struct World {
    sw: crate::sessionworld::World,
    conn: prw_store::store::Db,
    reg: Registry,
    dir: PathBuf,
}

impl World {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-settle-{}-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let state_dir = StateDir::new(&dir);
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        let sw = crate::sessionworld::World::new(name);
        Self { sw, conn, reg, dir }
    }

    fn setup_running_pass(&mut self, event_at: i64) {
        let state_dir = StateDir::new(&self.dir);
        for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
            Call {
                tbl: "pr",
                key: PR_KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, BEGAN)
            .unwrap();
        }
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &state_dir, BEGAN);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ReviewPass::of(PR_KEY).queue(&mut ctx).unwrap();
        ReviewPass::of(PR_KEY)
            .advance(&mut ctx, PassEvent::Start, Who::App)
            .unwrap();
        ReviewPass::of(PR_KEY)
            .started(&mut ctx, SESSION_ID, ByHand::No)
            .unwrap();
        let sid: prw_types::SessionId = SESSION_ID.parse().unwrap();
        let record = Record {
            kind: Kind::Review,
            pr: PR_KEY.into(),
            host: Some(sid.clone()),
            since: BEGAN,
            began: BEGAN,
            state: "starting".into(),
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        self.conn
            .write(|tx| tx.exec(
                &format!(
                    "UPDATE sessions SET state = 'ended', event_at = {event_at} WHERE id = '{SESSION_ID}'"
                ),
                [],
            ))
            .unwrap();
    }

    fn last_pass_move(&self) -> (String, String) {
        self.conn
            .rx().query_row(
                "SELECT event, \"by\" FROM moves WHERE tbl = 'pass' AND key = ?1 ORDER BY version DESC LIMIT 1",
                [PR_KEY],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_missing_cli_is_named_with_the_settings_section_that_signs_it_in() {
    let w = World::new("lacking-cli");
    std::env::set_var("PATH", &w.dir);
    std::env::set_var("PRW_PLACES", "");
    Act::lacking(&StateDir::new(&w.dir));
    let records = prw_errors::Record::list(&w.conn, false).unwrap();
    let hints: Vec<_> = records
        .iter()
        .map(|record| record.fix_hint.as_deref())
        .collect();
    assert_eq!(
        hints,
        [Some(
            "Install Claude Code, then sign in at Settings › AI provider. Or turn Automatic review off."
        )]
    );
}

#[test]
fn a_review_pass_whose_session_closed_before_beginning_ends_stopped_not_done() {
    let mut w = World::new("never-began");
    w.setup_running_pass(0);
    let state_dir = StateDir::new(&w.dir);
    let mut ctx = Ctx::at(&mut w.conn, &w.reg, &state_dir, BEGAN + 601);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    let mocks = crate::sessionworld::Mocks::default();
    Act::settle(
        &mut ctx,
        &state_dir,
        &w.sw.sessions,
        &w.sw.programs,
        &mocks.claude,
        &mocks.notifier,
    )
    .unwrap();

    assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(Pass::Queued));
    assert_eq!(w.last_pass_move(), ("queue".to_string(), "app".to_string()));
    let runs = Runs::list(&w.conn, PR_KEY).unwrap();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
    assert_eq!(runs[0]["tone"], "red", "{runs:?}");
}

impl World {
    fn ctx_at<'a>(&'a mut self, state_dir: &'a StateDir, now: i64) -> Ctx<'a> {
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ctx
    }

    fn settle_at(&mut self, now: i64) {
        let state_dir = StateDir::new(&self.dir);
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        let mocks = crate::sessionworld::Mocks::default();
        Act::settle(
            &mut ctx,
            &state_dir,
            &self.sw.sessions,
            &self.sw.programs,
            &mocks.claude,
            &mocks.notifier,
        )
        .unwrap();
    }

    fn move_pass(&mut self, event: PassEvent, who: Who) {
        let state_dir = StateDir::new(&self.dir);
        let mut ctx = self.ctx_at(&state_dir, BEGAN + 30);
        ReviewPass::of(PR_KEY)
            .advance(&mut ctx, event, who)
            .unwrap();
    }

    fn ended_head(&mut self) -> Option<String> {
        let state_dir = StateDir::new(&self.dir);
        let ctx = self.ctx_at(&state_dir, BEGAN);
        ReviewPass::of(PR_KEY).ended_head(&ctx).unwrap()
    }

    fn runs(&self) -> Vec<serde_json::Value> {
        Runs::list(&self.conn, PR_KEY).unwrap()
    }
}

#[test]
fn a_review_pass_whose_session_died_after_working_is_tried_again_not_ended_done() {
    let mut w = World::new("died");
    w.setup_running_pass(BEGAN + 30);
    w.settle_at(BEGAN + 60);

    assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(Pass::Queued));
    assert_eq!(w.last_pass_move(), ("queue".to_string(), "app".to_string()));
    assert_eq!(w.ended_head(), None);
    let runs = w.runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
    assert_eq!(runs[0]["tone"], "red", "{runs:?}");
}

#[test]
fn a_review_pass_that_dies_twice_stops_and_shows_why() {
    let mut w = World::new("died-twice");
    w.setup_running_pass(BEGAN + 30);
    w.settle_at(BEGAN + 60);
    w.move_pass(PassEvent::Start, Who::App);
    let state_dir = StateDir::new(&w.dir);
    let mut ctx = w.ctx_at(&state_dir, BEGAN + 70);
    ReviewPass::of(PR_KEY)
        .started(&mut ctx, SESSION_ID, ByHand::No)
        .unwrap();
    w.conn
        .write(|tx| {
            tx.exec(
                &format!(
                    "UPDATE sessions SET state = 'ended', event_at = {} WHERE id = '{SESSION_ID}'",
                    BEGAN + 80
                ),
                [],
            )
        })
        .unwrap();
    w.settle_at(BEGAN + 90);

    assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(Pass::Ended));
    assert_eq!(w.last_pass_move(), ("hung".to_string(), "app".to_string()));
    let runs = w.runs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert!(
        runs.iter().all(|run| run["outcome"] == "stopped"
            && run["why"]
                .as_str()
                .is_some_and(|why| why.contains("PR Watch quit"))),
        "{runs:?}"
    );
}

#[test]
fn a_session_that_ended_after_its_own_end_command_is_left_alone() {
    for (event, after) in [
        (PassEvent::End, Pass::Ending),
        (PassEvent::Done, Pass::Ended),
    ] {
        let mut w = World::new("own-end");
        w.setup_running_pass(BEGAN + 30);
        w.move_pass(event, Who::Session(SESSION_ID));
        let before = w.last_pass_move();
        w.settle_at(BEGAN + 31);

        assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(after));
        assert_eq!(w.last_pass_move(), before);
        assert!(w.runs().is_empty(), "{:?}", w.runs());
    }
}

#[test]
fn an_immediate_retry_posts_the_stop_comment_and_dismisses_the_old_lock() {
    use crate::sessionworld::{World as ReviewWorld, KEY, NOW};
    use prw_core::config::Settings;
    use prw_core::githost::{Facts, ReviewEvent, Wrote};
    use prw_pr::picture::Picture;
    use prw_store::check::{AutoBranch, AutoWork, Round};
    use std::sync::{Arc, Mutex};

    const ID: &str = "orders-301-review";
    let mut w = ReviewWorld::new("retry-lock-order");
    w.watched();
    let state_dir = w.state_dir();
    Settings::put(&state_dir, &["me"], serde_json::json!("me")).unwrap();
    Settings::put(&state_dir, &["auto_review", "on"], serde_json::json!(true)).unwrap();
    let skill = state_dir.join("skills/prw-pr-review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-review\n---\n").unwrap();
    let home_skill = w.dir.join(".claude/skills/prw-pr-review");
    std::fs::create_dir_all(&home_skill).unwrap();
    std::fs::write(
        home_skill.join("SKILL.md"),
        "---\nname: prw-pr-review\n---\n",
    )
    .unwrap();
    w.picture(&Picture {
        key: KEY.into(),
        head: Some("0000301".parse().unwrap()),
        author: "ann".into(),
        mine: false,
        ..Picture::default()
    });
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW);
    Claim::take(
        &mut w.conn,
        KEY,
        &Claim::new(ID, "0000301", "ann", NOW),
        false,
    )
    .unwrap();
    Lock {
        id: "old-lock".into(),
        session: ID.into(),
        head: "0000301".into(),
        step: 3,
        began: NOW,
        at: NOW + 3600,
        ..Lock::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();

    w.detached_until_ended(ID);
    w.sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({ "text": "" })));
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    let events = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let mut mocks = crate::sessionworld::Mocks::default();
    mocks.host.expect_review_off().returning(|_, _, _| false);
    mocks.host.expect_facts().returning(|_, _| {
        Ok(Facts {
            open: true,
            head: "0000301".parse().unwrap(),
            author: "ann".parse().unwrap(),
            base: "main".into(),
            default_branch: "main".into(),
        })
    });

    let ev_edit = Arc::clone(&events);
    mocks
        .host
        .expect_edit_review()
        .withf(|_, _, id, body| {
            id == "old-lock"
                && body.contains("The review hit its time limit. It tries once more by itself.")
        })
        .times(1)
        .returning(move |_, _, id, _| {
            ev_edit.lock().unwrap().push("edit_old");
            Wrote::Done(id.to_string())
        });
    let ev_dismiss = Arc::clone(&events);
    mocks
        .host
        .expect_dismiss()
        .withf(|_, _, id, _| id == "old-lock")
        .times(1)
        .returning(move |_, _, id, _| {
            ev_dismiss.lock().unwrap().push("dismiss_old");
            Wrote::Done(id.to_string())
        });
    let ev_new = Arc::clone(&events);
    mocks
        .host
        .expect_review()
        .withf(|_, _, event, head, _, _| {
            *event == ReviewEvent::RequestChanges && head.as_str() == "0000301"
        })
        .times(1)
        .returning(move |_, _, _, _, _, _| {
            ev_new.lock().unwrap().push("put_new");
            Wrote::Done("new-lock".into())
        });
    mocks
        .host
        .expect_fold_old_reviews()
        .times(1)
        .returning(|_, _, _| Ok(()));

    let mut found: () = ();
    let mut round = Round {
        state_dir: &state_dir,
        conn: &mut w.conn,
        registry: &w.reg,
        now: NOW + 3600,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &[],
        failed: &[],
        cut_prs: &[],
        left_behind: Vec::new(),
        main_shas: Round::no_shas(),
        jira_me: None,
        jira_updated: None,
        pictures: &(),
        found: &mut found,
    };
    let parts = crate::parts::ReviewParts {
        host: Some(&mocks.host),
        include_mine: true,
        ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
    };
    Act::run(&mut round, &parts);

    assert_eq!(
        *events.lock().unwrap(),
        vec!["edit_old", "dismiss_old", "put_new"]
    );
    let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
    assert_eq!(lock.id, "new-lock");
}

mod pr_over;

#[path = "set_aside.rs"]
mod set_aside;

mod paused {
    use super::unread::{time_limit, unread_reports};
    use super::Act;
    use crate::act::NOT_STARTED;
    use crate::claim::Claim;
    use crate::closes::Close;
    use crate::holds::{Hold, Reason};
    use crate::parts::ReviewParts;
    use crate::pass::ReviewPass;
    use crate::queue::Entry;
    use crate::reviewrules::Rules;
    use crate::rules::pass::ByHand;
    use crate::sessionworld::{Mocks, World, KEY, NOW, PR_UNREAD};
    use crate::short::{Kind as ShortKind, CONFLICT};
    use crate::stops::Stops;
    use prw_core::config::Settings;
    use prw_core::session::Kind;
    use prw_core::table::Who;
    use prw_pr::picture::Picture;
    use prw_pr::pictures::Pictures;
    use prw_sessions::record::Record;
    use prw_store::check::{AutoBranch, AutoWork, FailedRepo, Round};
    use prw_store::door::{Call, Kept};
    use prw_store::keep::Keep;
    use prw_store::pass::PassEvent;
    use prw_store::prjob::{MockJobSpawning, PrWork};
    use prw_types::loads::{Load, Loads};
    use std::sync::Arc;

    pub(super) const ID: &str = "orders-301-review";

    pub(super) fn paused(w: &mut World) {
        paused_by(w, Who::App);
    }

    pub(super) fn running(w: &mut World, picture: &Picture) {
        w.picture(picture);
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        Claim::take(&mut w.conn, KEY, &Claim::new(ID, "h301", "ann", NOW), false).unwrap();
        Hold::put(&mut w.conn, KEY, vec![queue_hold()]).unwrap();
        Entry::default().put(&mut w.conn, KEY).unwrap();
    }

    fn paused_by(w: &mut World, who: Who) {
        running(w, &open_picture());
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Pause, who).unwrap();
            pass.resume_next(ctx, Some(&crate::goeson::GoesOn::First))
                .unwrap();
        });
    }

    pub(super) fn discover(w: &mut World) {
        discover_at(w, NOW);
    }

    pub(super) fn discover_at(w: &mut World, now: i64) -> String {
        discover_with(w, now, false)
    }

    pub(super) fn discover_with(w: &mut World, now: i64, include_mine: bool) -> String {
        w.ctx(|state_dir, sessions, programs, ctx| {
            ctx.now = now;
            let close = Close::of(state_dir, sessions, programs);
            let hung = crate::hung::Hung::of(state_dir, sessions, programs);
            Act::discover(ctx, state_dir, &close, &hung, include_mine).unwrap();
            ReviewPass::of(KEY).state(ctx).unwrap().unwrap_or_default()
        })
    }

    pub(super) fn session_kind(w: &mut World, kind: &str) {
        w.conn
            .write(|tx| tx.exec("UPDATE sessions SET kind = ?1 WHERE id = ?2", [kind, ID]))
            .unwrap();
    }

    pub(super) fn pr_state(w: &World) -> String {
        Kept::read(&w.conn, "pr", KEY).unwrap().unwrap().state
    }

    pub(super) fn pr_back(w: &mut World, state: &str, picture: &Picture) {
        w.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = ?1 WHERE tbl = 'pr' AND key = ?2",
                    [state, KEY],
                )
            })
            .unwrap();
        w.picture(picture);
    }

    pub(super) fn open_picture() -> Picture {
        Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        }
    }

    fn queue_hold() -> Hold {
        Hold {
            reason: Reason::Network,
            since: NOW - 30,
            until: None,
            limit: None,
        }
    }

    fn queued_by_hand(w: &mut World) {
        w.queued();
        w.picture(&open_picture());
        Hold::put(&mut w.conn, KEY, vec![queue_hold()]).unwrap();
        Entry {
            asked: Some(1),
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
    }

    fn lines_of_the_pr(said: &[String]) -> usize {
        said.iter().filter(|line| line.starts_with(KEY)).count()
    }

    pub(super) fn event(w: &mut World, event: &'static str) {
        event_at(w, event, NOW);
    }

    fn event_at(w: &mut World, event: &'static str, now: i64) {
        event_by(w, event, "check", now);
    }

    pub(super) fn held(w: &mut World) {
        event_by(w, "hold", "you", NOW);
    }

    fn event_by(w: &mut World, event: &'static str, by: &'static str, now: i64) {
        Call {
            tbl: "pr",
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut w.conn, &w.reg, now)
        .unwrap();
    }

    pub(super) fn gone(w: &mut World) {
        let state =
            w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).state(ctx).unwrap().unwrap_or_default());
        assert!(state != "paused" && state != "queued", "{state}");
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        assert_eq!(
            Claim::of_session(&w.conn, ID).unwrap(),
            Vec::<String>::new()
        );
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), Vec::<Hold>::new());
    }

    fn open_mine(w: &mut World, prs: usize) {
        for number in 0..prs {
            let key = format!("orders#{}", 400 + number);
            for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
                Call {
                    tbl: "pr",
                    key: &key,
                    event,
                    by,
                    version: None,
                    why: Some(event),
                    job_kind: None,
                }
                .send(&mut w.conn, &w.reg, NOW)
                .unwrap();
            }
            w.picture(&Picture {
                key: key.clone(),
                head: "abc1230".parse().ok(),
                mine: true,
                ..Picture::default()
            });
        }
    }

    fn pass_state_lists_over(prs: usize) -> usize {
        let mut w = World::new(&format!("paused-lists-{prs}"));
        open_mine(&mut w, prs);
        Loads::reset();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let close = Close::of(state_dir, sessions, programs);
            let hung = crate::hung::Hung::of(state_dir, sessions, programs);
            Act::discover(ctx, state_dir, &close, &hung, true).unwrap();
        });
        Loads::count(Load::PassStates)
    }

    fn settings_reads_over(prs: usize) -> u64 {
        let mut w = World::new(&format!("settings-reads-{prs}"));
        open_mine(&mut w, prs);
        let before = prw_core::configkept::ConfigKept::stats();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let close = Close::of(state_dir, sessions, programs);
            let hung = crate::hung::Hung::of(state_dir, sessions, programs);
            Act::discover(ctx, state_dir, &close, &hung, true).unwrap();
        });
        prw_core::configkept::ConfigKept::stats() - before
    }

    #[test]
    fn a_round_reads_the_settings_file_the_same_times_whatever_the_number_of_prs() {
        let few = settings_reads_over(3);
        let many = settings_reads_over(30);
        assert_eq!(many, few);
    }

    #[test]
    fn a_round_lists_the_pass_states_once_whatever_the_number_of_prs() {
        let few = pass_state_lists_over(3);
        let many = pass_state_lists_over(12);
        assert_eq!(many, few);
    }

    #[test]
    fn a_paused_pass_of_a_merged_or_closed_pr_ends_its_session_and_lets_go_of_its_claims() {
        for (name, ended) in [("merged", "merged"), ("closed", "closed")] {
            let mut w = World::new(&format!("paused-{name}"));
            paused(&mut w);
            event(&mut w, ended);
            w.gone_on_end();
            w.ends(ID, 1);
            discover(&mut w);
            gone(&mut w);
        }
    }

    #[test]
    fn a_paused_pass_of_a_pr_that_turned_draft_ends_its_session_and_lets_go_of_its_claims() {
        let mut w = World::new("paused-draft");
        paused(&mut w);
        let mut picture = Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        };
        picture.flags.draft = true;
        w.picture(&picture);
        w.gone_on_end();
        w.ends(ID, 1);
        discover(&mut w);
        gone(&mut w);
    }

    #[test]
    fn a_paused_pass_of_a_merged_pr_whose_session_cannot_be_read_stays_paused() {
        let mut w = World::new("paused-unread");
        paused(&mut w);
        event(&mut w, "merged");
        w.ends(ID, 0);
        w.conn
            .write(|tx| tx.exec("UPDATE sessions SET kind = 'unread' WHERE id = ?1", [ID]))
            .unwrap();
        discover(&mut w);
        w.ctx(|_, _, _, ctx| {
            assert_eq!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("paused")
            );
        });
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);
    }

    #[test]
    fn a_paused_pass_of_a_merged_pr_whose_session_cannot_be_read_is_dropped_at_twice_its_time_limit(
    ) {
        let mut w = World::new("paused-unread-twice-limit");
        paused(&mut w);
        event(&mut w, "merged");
        w.ends(ID, 0);
        let limit = time_limit(&w);
        session_kind(&mut w, "unread");

        assert_eq!(discover_at(&mut w, NOW + 2 * limit - 60), "paused");
        assert_eq!(unread_reports(&w).len(), 0);
        assert_eq!(discover_at(&mut w, NOW + 2 * limit + 60), "ended");
        assert_eq!(discover_at(&mut w, NOW + 2 * limit + 120), "ended");
        session_kind(&mut w, "review");

        let reports = unread_reports(&w);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].count, 1);
        assert_eq!(reports[0].severity, "warning");
        assert!(reports[0].message.contains(KEY), "{}", reports[0].message);
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), Vec::<Hold>::new());
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "working"
        );
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);
    }

    #[test]
    fn a_paused_pass_of_an_open_pr_whose_session_cannot_be_read_stays_paused_past_twice_its_time_limit(
    ) {
        let mut w = World::new("paused-open-twice-limit");
        paused(&mut w);
        w.ends(ID, 0);
        let limit = time_limit(&w);
        session_kind(&mut w, "unread");
        assert_eq!(discover_at(&mut w, NOW + 2 * limit + 60), "paused");
        assert_eq!(unread_reports(&w).len(), 0);
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);
    }

    #[test]
    fn a_paused_pass_whose_pr_and_session_cannot_be_read_stays_paused_past_twice_its_time_limit() {
        for sql in PR_UNREAD {
            let mut w = World::new("paused-both-unread");
            paused(&mut w);
            w.ends(ID, 0);
            let limit = time_limit(&w);
            session_kind(&mut w, "unread");
            w.pr_unread(sql);
            assert_eq!(discover_at(&mut w, NOW + 2 * limit + 60), "paused", "{sql}");
            assert_eq!(unread_reports(&w).len(), 0, "{sql}");
            assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1, "{sql}");
        }
    }

    #[test]
    fn a_paused_pass_whose_pr_cannot_be_read_stays_paused_and_keeps_its_session() {
        for sql in PR_UNREAD {
            let mut w = World::new("paused-pr-unread");
            paused(&mut w);
            w.gone_on_end();
            w.pr_unread(sql);
            let (state, said) = prw_core::log::captured(|| discover_at(&mut w, NOW));
            assert_eq!(state, "paused", "{sql}");
            assert_eq!(
                Record::get(&w.conn, &ID.parse().unwrap())
                    .unwrap()
                    .unwrap()
                    .state,
                "working",
                "{sql}"
            );
            assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1, "{sql}");
            assert_eq!(
                said.iter().filter(|line| line.starts_with(KEY)).count(),
                1,
                "{said:?}"
            );
        }
    }

    #[test]
    fn a_review_queued_by_hand_whose_pr_cannot_be_read_stays_queued() {
        for sql in PR_UNREAD {
            let mut w = World::new("queued-pr-unread");
            queued_by_hand(&mut w);
            let open = pr_state(&w);
            w.pr_unread(sql);
            let (state, said) = prw_core::log::captured(|| discover_at(&mut w, NOW));
            assert_eq!(state, "queued", "{sql}");
            let entry = Entry::get(&w.conn, KEY).unwrap();
            assert_eq!(entry.and_then(|entry| entry.asked), Some(1), "{sql}");
            assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), [queue_hold()], "{sql}");
            assert_eq!(lines_of_the_pr(&said), 1, "{said:?}");

            pr_back(&mut w, &open, &open_picture());
            assert_eq!(discover_at(&mut w, NOW + 60), "queued", "{sql}");
            let entry = Entry::get(&w.conn, KEY).unwrap();
            assert_eq!(entry.and_then(|entry| entry.asked), Some(1), "{sql}");
        }
    }

    #[test]
    fn a_queued_short_pass_whose_picture_cannot_be_read_stays_queued() {
        let mut w = World::new("queued-short-unread");
        w.watched();
        w.opened();
        let open = pr_state(&w);
        let mut conflicted = open_picture();
        conflicted.main_diff.conflicts = true;
        w.picture(&conflicted);
        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .queue_short(ctx, &CONFLICT.note("abc1230"))
                .unwrap();
        });
        Hold::put(&mut w.conn, KEY, vec![queue_hold()]).unwrap();
        Entry {
            short: true,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        w.pr_unread(PR_UNREAD[1]);
        let (state, said) = prw_core::log::captured(|| discover_at(&mut w, NOW));
        assert_eq!(state, "queued");
        let entry = Entry::get(&w.conn, KEY).unwrap();
        assert_eq!(entry.map(|entry| entry.short), Some(true));
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), [queue_hold()]);
        assert_eq!(lines_of_the_pr(&said), 1, "{said:?}");

        pr_back(&mut w, &open, &conflicted);
        assert_eq!(discover_at(&mut w, NOW + 60), "queued");
        let entry = Entry::get(&w.conn, KEY).unwrap();
        assert_eq!(entry.map(|entry| entry.short), Some(true));
    }

    #[test]
    fn a_conflict_gone_for_one_round_before_its_pass_started_is_queued_again() {
        let mut w = World::new("queued-short-gone");
        w.watched();
        w.opened();
        let mut picture = open_picture();
        let mut look = |conflicts: bool| {
            picture.main_diff.conflicts = conflicts;
            w.picture(&picture);
            w.ctx(|state_dir, _, _, ctx| ShortKind::look(ctx, state_dir).unwrap());
            let state = discover_at(&mut w, NOW);
            let short = Entry::get(&w.conn, KEY).unwrap().map(|entry| entry.short);
            (state, short)
        };
        assert_eq!(look(true), ("queued".into(), Some(true)));
        assert_eq!(look(false), ("ended".into(), None));
        assert_eq!(look(true), ("queued".into(), Some(true)));
    }

    #[test]
    fn a_queued_review_of_a_closed_or_draft_pr_leaves_the_queue() {
        for change in ["closed", "draft"] {
            let mut w = World::new(&format!("queued-{change}"));
            queued_by_hand(&mut w);
            if change == "closed" {
                event(&mut w, "closed");
            } else {
                let mut draft = open_picture();
                draft.flags.draft = true;
                w.picture(&draft);
            }
            assert_ne!(discover_at(&mut w, NOW), "queued", "{change}");
            assert!(Entry::get(&w.conn, KEY).unwrap().is_none(), "{change}");
            assert!(Hold::kept(&w.conn, KEY).unwrap().is_empty(), "{change}");
        }
    }

    #[test]
    fn a_not_started_note_stays_while_its_pr_cannot_be_read_and_goes_when_the_pr_closes() {
        let note = |w: &World| Keep::on(&w.conn).note_get(NOT_STARTED, KEY).unwrap();
        for sql in PR_UNREAD {
            let mut w = World::new("not-started-unread");
            w.opened();
            w.picture(&open_picture());
            let open = pr_state(&w);
            Keep::on(&w.conn)
                .note_put(NOT_STARTED, KEY, "too big")
                .unwrap();
            w.pr_unread(sql);
            discover(&mut w);
            assert_eq!(note(&w).as_deref(), Some("too big"), "{sql}");

            pr_back(&mut w, &open, &open_picture());
            event(&mut w, "closed");
            discover(&mut w);
            assert_eq!(note(&w), None, "{sql}");
        }
    }

    #[test]
    fn a_paused_pass_of_a_merged_pr_whose_picture_cannot_be_read_ends_its_session() {
        let mut w = World::new("paused-merged-picture-unread");
        paused(&mut w);
        event(&mut w, "merged");
        w.gone_on_end();
        w.ends(ID, 1);
        w.pr_unread(PR_UNREAD[1]);
        discover(&mut w);
        gone(&mut w);
    }

    #[test]
    fn a_paused_pass_whose_pr_is_no_longer_kept_ends_its_session() {
        let mut w = World::new("paused-pr-forgotten");
        paused(&mut w);
        w.gone_on_end();
        w.ends(ID, 1);
        w.pr_unread("DELETE FROM states WHERE tbl = 'pr' AND key = ?1");
        discover(&mut w);
        gone(&mut w);
    }

    #[test]
    fn a_pass_paused_long_before_its_pr_merged_is_dropped_at_twice_its_time_limit_after_the_merge()
    {
        let mut w = World::new("paused-long-before-merge");
        paused(&mut w);
        w.ends(ID, 0);
        let limit = time_limit(&w);
        let merged = NOW + 10 * limit;
        event_at(&mut w, "merged", merged);
        session_kind(&mut w, "unread");

        assert_eq!(discover_at(&mut w, merged + 60), "paused");
        assert_eq!(discover_at(&mut w, merged + 2 * limit - 60), "paused");
        assert_eq!(unread_reports(&w).len(), 0);
        assert_eq!(discover_at(&mut w, merged + 2 * limit + 60), "ended");
        assert_eq!(unread_reports(&w).len(), 1);
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);
    }

    #[test]
    fn a_pass_paused_long_before_its_pr_turned_draft_is_dropped_at_twice_its_time_limit_after_that()
    {
        let mut w = World::new("paused-long-before-draft");
        paused(&mut w);
        w.ends(ID, 0);
        let limit = time_limit(&w);
        let drafted = NOW + 10 * limit;
        event_at(&mut w, "made_draft", drafted);
        let mut picture = Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        };
        picture.flags.draft = true;
        w.picture(&picture);
        session_kind(&mut w, "unread");

        assert_eq!(discover_at(&mut w, drafted + 60), "paused");
        assert_eq!(discover_at(&mut w, drafted + 2 * limit - 60), "paused");
        assert_eq!(unread_reports(&w).len(), 0);
        assert_eq!(discover_at(&mut w, drafted + 2 * limit + 60), "ended");
        assert_eq!(unread_reports(&w).len(), 1);
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);
    }

    #[test]
    fn a_paused_pass_of_an_open_pr_stays_paused() {
        let mut w = World::new("paused-open");
        paused(&mut w);
        w.ends(ID, 0);
        discover(&mut w);
        w.ctx(|_, _, _, ctx| {
            assert_eq!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("paused")
            );
        });
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);
    }

    #[test]
    fn a_review_cut_off_by_the_network_stays_paused_through_checks_while_its_repo_is_unread() {
        let mut w = World::new("paused-ping-pong");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.picture(&Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        });
        w.sessions.expect_screen().returning(|_| {
            Ok(serde_json::json!({"lines": ["API Error: Unable to connect to API (ECONNREFUSED)"]}))
        });
        w.sessions
            .expect_info()
            .returning(|_| Ok(serde_json::json!({"attached": true})));
        w.sessions.expect_send().times(0);
        let failed = [FailedRepo {
            repo: "orders".into(),
            why: "connection refused".into(),
            network: true,
        }];
        for round in 0..2 {
            whole_round(&mut w, NOW + 60 * round, &failed);
            assert_eq!(state(&mut w), "paused", "round {round}");
        }
    }

    fn whole_round(w: &mut World, now: i64, failed: &[FailedRepo]) {
        let state_dir = w.state_dir();
        let mocks = Mocks::default();
        let mut found: () = ();
        let mut at = Round {
            state_dir: &state_dir,
            conn: &mut w.conn,
            registry: &w.reg,
            now,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            repos: &[],
            failed,
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &(),
            found: &mut found,
        };
        let parts = ReviewParts {
            include_mine: true,
            ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
        };
        Act::run(&mut at, &parts);
    }

    fn waits_two_rounds_then_starts(w: &mut World, sql: &str, waits_as: &str) {
        w.reg
            .run_jobs_on(Arc::new(MockJobSpawning::runs("orders#399")));
        let open = pr_state(w);
        w.pr_unread(sql);
        for round in 0..2 {
            whole_round(w, NOW + 60 * round, &[]);
            assert_eq!(state(w), waits_as, "round {round} {sql}");
            assert!(Entry::get(&w.conn, KEY).unwrap().is_some(), "{sql}");
        }
        pr_back(w, &open, &open_picture());
        let starts = MockJobSpawning::starts_once(KEY, PrWork::Review { resuming: false });
        w.reg.run_jobs_on(Arc::new(starts));
        whole_round(w, NOW + 120, &[]);
        assert_eq!(state(w), "queued", "{sql}");
    }

    #[test]
    fn a_paused_review_whose_session_died_waits_whole_rounds_while_its_pr_cannot_be_read() {
        for sql in PR_UNREAD {
            let mut w = World::new("rounds-paused-unread");
            paused(&mut w);
            session_ended(&mut w);
            waits_two_rounds_then_starts(&mut w, sql, "paused");
        }
    }

    #[test]
    fn a_review_queued_by_hand_waits_whole_rounds_while_its_pr_cannot_be_read() {
        for sql in PR_UNREAD {
            let mut w = World::new("rounds-queued-unread");
            queued_by_hand(&mut w);
            waits_two_rounds_then_starts(&mut w, sql, "queued");
        }
    }

    pub(super) fn settle(w: &mut World, now: i64) {
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            ctx.now = now;
            Act::settle(
                ctx,
                state_dir,
                sessions,
                programs,
                &mocks.claude,
                &mocks.notifier,
            )
            .unwrap();
        });
    }

    pub(super) fn session_ended(w: &mut World) {
        w.conn
            .write(|tx| {
                tx.exec(
                    &format!("UPDATE sessions SET state = 'ended' WHERE id = '{ID}'"),
                    [],
                )
            })
            .unwrap();
    }

    fn state(w: &mut World) -> String {
        w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).state(ctx).unwrap().unwrap_or_default())
    }

    fn ended_head(w: &mut World) -> Option<String> {
        w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).ended_head(ctx).unwrap())
    }

    pub(super) fn quit_mid_review(runs: &[serde_json::Value]) -> bool {
        runs.iter().all(|run| {
            run["outcome"] == "stopped"
                && run["why"]
                    .as_str()
                    .is_some_and(|why| why.contains("PR Watch quit"))
        })
    }

    #[test]
    fn a_paused_review_whose_session_died_goes_on_first_and_is_never_counted_as_reviewed() {
        let mut w = World::new("paused-died");
        paused(&mut w);
        Entry {
            at: NOW - 600,
            lines: 1,
            ..Entry::default()
        }
        .put(&mut w.conn, "orders#302")
        .unwrap();
        session_ended(&mut w);
        settle(&mut w, NOW);

        assert_eq!(state(&mut w), "queued");
        assert_eq!(ended_head(&mut w), None);
        let runs = crate::runs::Runs::list(&w.conn, KEY).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert!(quit_mid_review(&runs), "{runs:?}");
        let order = Entry::in_order(
            Entry::all(&w.conn).unwrap(),
            &Rules::read(&w.state_dir()),
            NOW,
        );
        assert_eq!(order.first().map(String::as_str), Some(KEY), "{order:?}");
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) enum Away {
        Draft,
        Held,
        Closed,
    }

    impl Away {
        pub(super) const ALL: [Self; 3] = [Self::Draft, Self::Held, Self::Closed];

        pub(super) fn leaves(self, w: &mut World) {
            let mut picture = open_picture();
            match self {
                Self::Draft => picture.flags.draft = true,
                Self::Held => held(w),
                Self::Closed => picture.closed = true,
            }
            read_on_github(w, picture);
        }

        pub(super) fn comes_back(self, w: &mut World) {
            let mut picture = open_picture();
            picture.flags.review_requested = matches!(self, Self::Held);
            read_on_github(w, picture);
        }
    }

    pub(super) fn read_on_github(w: &mut World, picture: Picture) {
        w.ctx(|_, _, _, ctx| Pictures::of(&[picture]).apply(ctx).unwrap());
    }

    pub(super) fn reviewed_by_itself(name: &str) -> World {
        let mut w = World::new(name);
        w.watched();
        Settings::put(
            &w.state_dir(),
            &["auto_review", "on"],
            serde_json::json!(true),
        )
        .unwrap();
        w
    }

    #[test]
    fn a_paused_review_whose_session_died_while_its_pr_was_away_ends_and_is_not_counted_as_reviewed(
    ) {
        for away in Away::ALL {
            let mut w = World::new("paused-died-away");
            paused(&mut w);
            away.leaves(&mut w);
            session_ended(&mut w);
            settle(&mut w, NOW);

            assert_eq!(state(&mut w), "ended", "{away:?}");
            assert_eq!(ended_head(&mut w), None, "{away:?}");
            gone(&mut w);
        }
    }

    #[test]
    fn a_pr_whose_paused_review_died_while_it_was_away_is_queued_when_it_comes_back() {
        for away in Away::ALL {
            let mut w = reviewed_by_itself("paused-died-back");
            paused(&mut w);
            away.leaves(&mut w);
            session_ended(&mut w);
            settle(&mut w, NOW);
            away.comes_back(&mut w);

            assert_eq!(discover_at(&mut w, NOW + 60), "queued", "{away:?}");
        }
    }

    #[test]
    fn a_pr_never_reviewed_is_queued_when_it_comes_back() {
        for away in Away::ALL {
            let mut w = reviewed_by_itself("no-pass-back");
            w.opened();
            away.leaves(&mut w);
            assert_eq!(discover_at(&mut w, NOW), "", "{away:?}");
            away.comes_back(&mut w);

            assert_eq!(discover_at(&mut w, NOW + 60), "queued", "{away:?}");
        }
    }

    fn waits_while_unread(who: Who, once_read: &str) {
        for sql in PR_UNREAD {
            let mut w = World::new("paused-died-pr-unread");
            paused_by(&mut w, who);
            let open = pr_state(&w);
            session_ended(&mut w);
            w.pr_unread(sql);
            settle(&mut w, NOW);
            assert_eq!(state(&mut w), "paused", "{sql}");
            assert_eq!(ended_head(&mut w), None, "{sql}");
            assert_eq!(Claim::of_session(&w.conn, ID).unwrap(), [KEY], "{sql}");

            pr_back(&mut w, &open, &open_picture());
            settle(&mut w, NOW + 60);
            assert_eq!(state(&mut w), once_read, "{sql}");
            assert_eq!(ended_head(&mut w), None, "{sql}");
        }
    }

    #[test]
    fn a_paused_review_whose_session_died_goes_on_once_its_pr_can_be_read() {
        waits_while_unread(Who::App, "queued");
    }

    #[test]
    fn a_review_paused_by_hand_whose_session_died_stays_paused_when_its_pr_cannot_be_read() {
        waits_while_unread(Who::You, "paused");
    }

    #[test]
    fn a_paused_review_of_someone_elses_pr_whose_session_died_keeps_its_lock_while_it_waits() {
        use crate::lock::Lock;
        use crate::lockbody::StopCause;
        let mut w = World::new("paused-died-lock");
        paused(&mut w);
        Lock {
            id: "old-lock".into(),
            session: ID.into(),
            head: "abc1230".into(),
            step: 3,
            began: NOW - 600,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        session_ended(&mut w);
        settle(&mut w, NOW);

        assert_eq!(state(&mut w), "queued");
        let lock = Lock::get(&w.conn, KEY).unwrap();
        assert_eq!(lock.as_ref().map(|lock| lock.id.as_str()), Some("old-lock"));
        assert_eq!(
            lock.and_then(|lock| lock.stop),
            Some(StopCause::Interrupted)
        );
    }

    #[test]
    fn a_paused_review_whose_session_dies_twice_stops_and_shows_why() {
        let mut w = World::new("paused-died-twice");
        w.picture(&Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        });
        paused(&mut w);
        session_ended(&mut w);
        settle(&mut w, NOW);
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, ID, ByHand::No).unwrap();
            pass.advance(ctx, PassEvent::Pause, Who::App).unwrap();
        });
        settle(&mut w, NOW + 60);

        assert_eq!(state(&mut w), "ended");
        let runs = crate::runs::Runs::list(&w.conn, KEY).unwrap();
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!(quit_mid_review(&runs), "{runs:?}");
    }

    #[test]
    fn a_review_paused_by_hand_whose_session_died_stays_paused_until_resume_then_goes_on() {
        let mut w = World::new("hand-paused-died");
        paused_by(&mut w, Who::You);
        session_ended(&mut w);
        settle(&mut w, NOW);

        assert_eq!(state(&mut w), "paused");
        assert_eq!(ended_head(&mut w), None);
        assert_eq!(Claim::of_session(&w.conn, ID).unwrap().len(), 1);

        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .advance(ctx, PassEvent::Resume, Who::You)
                .unwrap();
        });
        settle(&mut w, NOW + 60);

        assert_eq!(state(&mut w), "queued");
        assert_eq!(ended_head(&mut w), None);
        let runs = crate::runs::Runs::list(&w.conn, KEY).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert!(quit_mid_review(&runs), "{runs:?}");
    }

    fn resumed_by_you(w: &mut World) {
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Resume, Who::You).unwrap();
            pass.resume_next(ctx, None).unwrap();
        });
    }

    fn head_waits_for_a_push(w: &World) -> bool {
        Stops::waits(&w.conn, KEY, "abc1230").unwrap()
    }

    fn second_try_starts(w: &mut World) {
        session_ended(w);
        settle(w, NOW);
        assert_eq!(state(w), "queued");
        next_try_starts(w);
    }

    fn next_try_starts(w: &mut World) {
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, ID, ByHand::No).unwrap();
        });
        w.live_again(ID, NOW - 60);
    }

    fn second_try_paused_by_you_loses_its_session(name: &str) -> World {
        let mut w = World::new(name);
        running(&mut w, &open_picture());
        second_try_starts(&mut w);
        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .advance(ctx, PassEvent::Pause, Who::You)
                .unwrap();
        });
        session_ended(&mut w);
        settle(&mut w, NOW);
        assert_eq!(state(&mut w), "paused");
        resumed_by_you(&mut w);
        w
    }

    #[test]
    fn a_second_try_you_paused_goes_on_first_in_a_new_session_when_its_own_is_gone() {
        use crate::lock::Lock;
        let mut w = second_try_paused_by_you_loses_its_session("second-try-paused");
        Lock {
            id: "old-lock".into(),
            session: ID.into(),
            head: "abc1230".into(),
            ..Lock::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        settle(&mut w, NOW + 60);

        assert_eq!(state(&mut w), "queued");
        let entry = Entry::get(&w.conn, KEY).unwrap();
        assert_eq!(entry.and_then(|entry| entry.placed), Some(0));
        assert!(!head_waits_for_a_push(&w));
        let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
        assert!(lock.again);
    }

    #[test]
    fn a_second_try_you_paused_starts_only_once_more() {
        let mut w = second_try_paused_by_you_loses_its_session("second-try-once-more");
        settle(&mut w, NOW + 60);
        next_try_starts(&mut w);
        session_ended(&mut w);
        settle(&mut w, NOW + 120);

        assert_eq!(state(&mut w), "ended");
        assert!(head_waits_for_a_push(&w));
    }

    #[test]
    fn a_second_try_never_paused_is_given_up_when_its_session_dies() {
        let mut w = World::new("second-try-dies");
        running(&mut w, &open_picture());
        second_try_starts(&mut w);
        session_ended(&mut w);
        settle(&mut w, NOW + 60);

        assert_eq!(state(&mut w), "ended");
        assert!(head_waits_for_a_push(&w));
    }

    #[test]
    fn a_second_try_whose_session_dies_an_hour_after_your_resume_is_given_up() {
        const HOUR: i64 = 3600;
        let mut w = World::new("second-try-resumed-dies");
        Settings::put(
            &w.state_dir(),
            &["auto_review", "session_minutes"],
            serde_json::json!(240),
        )
        .unwrap();
        running(&mut w, &open_picture());
        second_try_starts(&mut w);
        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .advance(ctx, PassEvent::Pause, Who::You)
                .unwrap();
        });
        resumed_by_you(&mut w);
        w.live_again(ID, NOW + HOUR);
        session_ended(&mut w);
        settle(&mut w, NOW + HOUR + 60);

        assert_eq!(state(&mut w), "ended");
        assert!(head_waits_for_a_push(&w));
        let runs = crate::runs::Runs::list(&w.conn, KEY).unwrap();
        assert!(quit_mid_review(&runs), "{runs:?}");
    }

    #[test]
    fn a_round_keeps_the_lock_of_a_review_that_waits_for_a_free_worker() {
        use crate::lock::Lock;
        use prw_core::githost::Wrote;
        let mut w = World::new("retry-keeps-lock");
        w.watched();
        let state_dir = w.state_dir();
        Settings::put(&state_dir, &["me"], serde_json::json!("me")).unwrap();
        w.other_runs();
        w.sessions
            .expect_info()
            .returning(|_| Ok(serde_json::json!({"attached": false})));
        w.sessions
            .expect_screen()
            .returning(|_| Ok(serde_json::json!({"lines": []})));
        paused(&mut w);
        Lock {
            id: "old-lock".into(),
            session: ID.into(),
            head: "abc1230".into(),
            step: 3,
            began: NOW - 600,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        session_ended(&mut w);
        let mut mocks = Mocks::default();
        mocks.host.expect_review_off().returning(|_, _, _| false);
        mocks
            .host
            .expect_edit_review()
            .returning(|_, _, id, _| Wrote::Done(id.to_string()));
        mocks
            .host
            .expect_dismiss()
            .returning(|_, _, id, _| Wrote::Done(id.to_string()));
        let mut found: () = ();
        let mut round = Round {
            state_dir: &state_dir,
            conn: &mut w.conn,
            registry: &w.reg,
            now: NOW,
            settings: Settings::of(&state_dir),
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            repos: &[],
            failed: &[],
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &(),
            found: &mut found,
        };
        let parts = ReviewParts {
            host: Some(&mocks.host),
            include_mine: true,
            ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
        };
        Act::run(&mut round, &parts);

        assert_eq!(state(&mut w), "queued");
        let lock = Lock::get(&w.conn, KEY).unwrap();
        assert_eq!(lock.map(|lock| lock.id), Some("old-lock".to_string()));
    }
}

mod unread {
    use super::paused::{
        discover_at, open_picture, pr_back, pr_state, quit_mid_review, session_ended, settle,
    };
    use super::Act;
    use crate::claim::Claim;
    use crate::hung::Hung;
    use crate::parts::ReviewParts;
    use crate::pass::ReviewPass;
    use crate::queue::Entry;
    use crate::rules::pass::ByHand;
    use crate::runs::Runs;
    use crate::sessionworld::{Mocks, World, KEY, NOW, PR_UNREAD};
    use crate::stops::Stops;
    use prw_core::config::Settings;
    use prw_core::session::Kind;
    use prw_core::table::Who;
    use prw_pr::picture::Picture;
    use prw_pr::pr::Pr;
    use prw_sessions::record::Record;
    use prw_store::check::{AutoBranch, AutoWork, Round};
    use prw_store::pass::{def as pass_def, Pass, PassEvent};
    use prw_store::prjob::{MockJobSpawning, PrWork};
    use prw_store::testhelp::TestDb;
    use std::sync::Arc;

    const ID: &str = "orders-301-review";

    fn running(name: &str) -> World {
        let mut w = World::new(name);
        w.watched();
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        Claim::take(&mut w.conn, KEY, &Claim::new(ID, "h301", "ann", NOW), false).unwrap();
        w
    }

    fn state(w: &mut World) -> String {
        w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).state(ctx).unwrap().unwrap_or_default())
    }

    #[test]
    fn a_session_that_cannot_be_read_is_not_called_dead() {
        let mut w = running("unread-not-dead");
        let db = w.state_dir().db();
        TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
        settle(&mut w, NOW);
        TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();

        assert_eq!(state(&mut w), "running");
        assert_eq!(
            Claim::of_session(&w.conn, ID).unwrap(),
            vec![KEY.to_string()]
        );
        assert_eq!(
            crate::runs::Runs::list(&w.conn, KEY).unwrap(),
            Vec::<serde_json::Value>::new()
        );
    }

    #[test]
    fn a_session_whose_row_is_gone_is_dead_and_its_pass_ends_as_hung() {
        let mut w = running("row-gone");
        w.conn
            .write(|tx| tx.exec("DELETE FROM sessions WHERE id = ?1", [ID]))
            .unwrap();
        settle(&mut w, NOW);

        assert_eq!(state(&mut w), "queued");
        assert_eq!(
            Claim::of_session(&w.conn, ID).unwrap(),
            Vec::<String>::new()
        );
        let runs = crate::runs::Runs::list(&w.conn, KEY).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
    }

    fn queued_to_be_tried_again(w: &mut World) {
        assert_eq!(state(w), "queued");
        let entry = Entry::get(&w.conn, KEY).unwrap();
        assert_eq!(entry.map(|entry| entry.retry), Some(true));
        assert!(!Stops::waits(&w.conn, KEY, "abc1230").unwrap());
    }

    #[test]
    fn a_running_review_whose_session_died_is_tried_again_when_its_pr_cannot_be_read() {
        for sql in PR_UNREAD {
            let mut w = running("died-pr-unread");
            let open = pr_state(&w);
            session_ended(&mut w);
            w.pr_unread(sql);
            let ((), said) = prw_core::log::captured(|| settle(&mut w, NOW));
            queued_to_be_tried_again(&mut w);
            let told = format!("{KEY}: its review is tried again once its PR can be read: ");
            assert_eq!(
                said.iter().filter(|line| line.starts_with(&told)).count(),
                1,
                "{said:?}"
            );

            pr_back(&mut w, &open, &open_picture());
            assert_eq!(discover_at(&mut w, NOW + 60), "queued", "{sql}");
            queued_to_be_tried_again(&mut w);
        }
    }

    #[test]
    fn a_review_to_be_tried_again_leaves_the_queue_once_its_pr_is_read_as_closed() {
        for sql in PR_UNREAD {
            let mut w = running("died-pr-unread-closed");
            session_ended(&mut w);
            w.pr_unread(sql);
            settle(&mut w, NOW);
            queued_to_be_tried_again(&mut w);

            pr_back(&mut w, Pr::Closed.id(), &open_picture());
            assert_ne!(discover_at(&mut w, NOW + 60), "queued", "{sql}");
            assert!(Entry::get(&w.conn, KEY).unwrap().is_none(), "{sql}");
        }
    }

    #[test]
    fn a_review_that_dies_twice_while_its_pr_cannot_be_read_stops_and_shows_why() {
        for sql in PR_UNREAD {
            let mut w = running("died-twice-pr-unread");
            let open = pr_state(&w);
            session_ended(&mut w);
            w.pr_unread(sql);
            settle(&mut w, NOW);
            queued_to_be_tried_again(&mut w);

            pr_back(&mut w, &open, &open_picture());
            w.ctx(|_, _, _, ctx| {
                let pass = ReviewPass::of(KEY);
                pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
                pass.started(ctx, ID, ByHand::No).unwrap();
            });
            w.pr_unread(sql);
            settle(&mut w, NOW + 60);

            assert_eq!(state(&mut w), "ended", "{sql}");
            assert!(Entry::get(&w.conn, KEY).unwrap().is_none(), "{sql}");
            assert!(Stops::waits(&w.conn, KEY, "abc1230").unwrap(), "{sql}");
            let runs = Runs::list(&w.conn, KEY).unwrap();
            assert_eq!(runs.len(), 2, "{runs:?}");
            assert!(quit_mid_review(&runs), "{runs:?}");
        }
    }

    pub(super) fn time_limit(w: &World) -> i64 {
        let minutes = pass_def(Pass::Running)
            .minutes(&Settings::of(&w.state_dir()))
            .unwrap();
        i64::from(minutes) * 60
    }

    pub(super) fn unread_reports(w: &World) -> Vec<prw_errors::Record> {
        prw_errors::Record::list(&w.conn, true)
            .unwrap()
            .into_iter()
            .filter(|record| record.source == format!("hung:{KEY}:session"))
            .collect()
    }

    #[test]
    fn an_overdue_review_whose_session_cannot_be_read_ends_at_twice_its_time_limit() {
        let mut w = running("unread-twice-limit");
        w.ends(ID, 0);
        let limit = time_limit(&w);
        let db = w.state_dir().db();
        TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
        let state_at = |w: &mut World, now: i64| {
            w.ctx(|state_dir, sessions, programs, ctx| {
                ctx.now = now;
                Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
                ReviewPass::of(KEY).state(ctx).unwrap().unwrap_or_default()
            })
        };

        assert_eq!(state_at(&mut w, NOW + limit + 60), "running");
        assert_eq!(state_at(&mut w, NOW + 2 * limit - 60), "running");
        assert_eq!(unread_reports(&w).len(), 0);
        assert_eq!(
            Claim::of_session(&w.conn, ID).unwrap(),
            vec![KEY.to_string()]
        );
        assert_eq!(state_at(&mut w, NOW + 2 * limit + 60), "queued");
        assert_eq!(
            Claim::of_session(&w.conn, ID).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(state_at(&mut w, NOW + 2 * limit + 120), "queued");
        TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();

        let runs = Runs::list(&w.conn, KEY).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
        let reports = unread_reports(&w);
        assert_eq!(reports.len(), 1, "{:?}", reports.len());
        assert_eq!(reports[0].count, 1);
        assert_eq!(reports[0].severity, "warning");
        assert!(reports[0].message.contains(KEY), "{}", reports[0].message);
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "working"
        );
    }

    #[test]
    fn an_unreadable_review_session_holds_back_only_its_own_pr() {
        const OTHER: &str = "orders#302";
        const OTHER_ID: &str = "orders-302-review";
        let mut w = World::new("unread-other-pr");
        w.watched();
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.runs_unread(ID);
        w.picture(&Picture {
            key: OTHER.into(),
            head: "def4560".parse().ok(),
            ..Picture::default()
        });
        w.ctx(|_, _, _, ctx| {
            prw_pr::request::PullRequest::first_seen(
                ctx,
                OTHER,
                prw_pr::event::PrEvent::SeenOpen,
                prw_pr::pr::Pr::WaitsForApproval,
            )
            .unwrap();
            let pass = ReviewPass::of(OTHER);
            pass.queue(ctx).unwrap();
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, OTHER_ID, ByHand::No).unwrap();
        });
        w.ends(ID, 0);
        let limit = time_limit(&w);
        let settle = |w: &mut World, now: i64| {
            let mocks = Mocks::default();
            let (done, said) = prw_core::log::captured(|| {
                w.ctx(|state_dir, sessions, programs, ctx| {
                    ctx.now = now;
                    Act::settle(
                        ctx,
                        state_dir,
                        sessions,
                        programs,
                        &mocks.claude,
                        &mocks.notifier,
                    )
                })
            });
            done.unwrap();
            said
        };
        let state = |w: &mut World, key: &str| {
            w.ctx(|_, _, _, ctx| ReviewPass::of(key).state(ctx).unwrap().unwrap_or_default())
        };

        let said = settle(&mut w, NOW + limit + 60);
        assert_eq!(state(&mut w, KEY), "running");
        assert_eq!(state(&mut w, OTHER), "queued");
        let runs = Runs::list(&w.conn, OTHER).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
        assert_eq!(unread_reports(&w).len(), 0);
        assert!(
            said.iter()
                .any(|line| line
                    .starts_with(&format!("{KEY}: its review session could not be read: "))),
            "{said:?}"
        );

        settle(&mut w, NOW + 2 * limit - 60);
        assert_eq!(state(&mut w, KEY), "running");
        assert_eq!(unread_reports(&w).len(), 0);

        settle(&mut w, NOW + 2 * limit + 60);
        assert_ne!(state(&mut w, KEY), "running");
        settle(&mut w, NOW + 2 * limit + 120);
        let reports = unread_reports(&w);
        assert_eq!(reports.len(), 1, "{}", reports.len());
        assert_eq!(reports[0].count, 1);
    }

    pub(super) fn round_at(w: &mut World, now: i64) -> Vec<String> {
        let state_dir = w.state_dir();
        let mocks = Mocks::default();
        let mut found: () = ();
        let mut round = Round {
            state_dir: &state_dir,
            conn: &mut w.conn,
            registry: &w.reg,
            now,
            settings: Settings::of(&state_dir),
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            repos: &[],
            failed: &[],
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &(),
            found: &mut found,
        };
        let parts = ReviewParts {
            include_mine: true,
            ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
        };
        prw_core::log::captured(|| Act::run(&mut round, &parts)).1
    }

    #[test]
    fn a_round_goes_on_past_a_session_row_it_cannot_read() {
        let mut w = World::new("unread-round");
        w.watched();
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.runs_unread(ID);
        w.picture(&Picture {
            key: OTHER.into(),
            head: "def4560".parse().ok(),
            ..Picture::default()
        });
        w.ctx(|_, _, _, ctx| {
            prw_pr::request::PullRequest::first_seen(
                ctx,
                OTHER,
                prw_pr::event::PrEvent::SeenOpen,
                prw_pr::pr::Pr::WaitsForApproval,
            )
            .unwrap();
            let pass = ReviewPass::of(OTHER);
            pass.queue(ctx).unwrap();
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, "orders-302-review", ByHand::No).unwrap();
        });
        w.ends(ID, 0);
        let now = NOW + time_limit(&w) + 60;
        let said = round_at(&mut w, now);

        let state = |w: &mut World, key: &str| {
            w.ctx(|_, _, _, ctx| ReviewPass::of(key).state(ctx).unwrap().unwrap_or_default())
        };
        assert_eq!(state(&mut w, KEY), "running", "{said:?}");
        assert_eq!(state(&mut w, OTHER), "queued", "{said:?}");
        let runs = Runs::list(&w.conn, OTHER).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
        let row = format!("{KEY}: its session {ID} could not be read: ");
        assert_eq!(
            said.iter().filter(|line| line.starts_with(&row)).count(),
            1,
            "{said:?}"
        );
        assert!(
            !said.iter().any(|line| line.starts_with("review: ")),
            "{said:?}"
        );
    }

    const OTHER: &str = "orders#302";

    fn round_that_starts_only(key: &'static str, seen: &[(&str, bool)], unreadable: bool) {
        let mut w = World::new("own-pr");
        w.watched();
        for (key, mine) in seen {
            w.picture(&Picture {
                key: (*key).into(),
                head: "def4560".parse().ok(),
                mine: *mine,
                ..Picture::default()
            });
            w.ctx(|_, _, _, ctx| {
                prw_pr::request::PullRequest::first_seen(
                    ctx,
                    key,
                    prw_pr::event::PrEvent::SeenOpen,
                    prw_pr::pr::Pr::WaitsForApproval,
                )
                .unwrap();
                if !mine {
                    ReviewPass::of(key).queue(ctx).unwrap();
                    Entry {
                        asked: Some(1),
                        ..Entry::default()
                    }
                    .put(ctx.conn, key)
                    .unwrap();
                }
            });
        }
        if unreadable {
            w.live(ID, Kind::Review, "working", NOW - 60);
            w.runs_unread(ID);
        }
        w.reg.run_jobs_on(Arc::new(MockJobSpawning::starts_once(
            key,
            PrWork::Review { resuming: false },
        )));
        let said = round_at(&mut w, NOW);
        let own = w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).state(ctx).unwrap());
        assert_eq!(own.as_deref() == Some("queued"), !unreadable, "{said:?}");
        assert_eq!(
            said.iter()
                .any(|line| line.starts_with(&format!("{KEY}: not looked at for a review: "))),
            unreadable,
            "{said:?}"
        );
        assert!(
            !said.iter().any(|line| line.starts_with("review: ")),
            "{said:?}"
        );
    }

    #[test]
    fn your_own_pr_goes_in_line_and_starts_when_no_session_holds_it() {
        round_that_starts_only(KEY, &[(KEY, true)], false);
    }

    #[test]
    fn a_session_of_your_own_pr_that_cannot_be_read_holds_back_only_that_pr() {
        round_that_starts_only(OTHER, &[(KEY, true), (OTHER, false)], true);
    }
}

mod one_bad_pr;

#[test]
fn a_missing_ai_program_is_said_with_what_stops_the_reviews_that_need_it() {
    let state_dir = StateDir::new(prw_types::fresh_dir("prw-rv-lacking"));
    let no_programs = prw_types::fresh_dir("prw-rv-lacking-bin");
    std::env::set_var("PATH", &no_programs);
    std::env::set_var("PRW_PLACES", &no_programs);
    let install = "Install Claude Code, then sign in at Settings › AI provider.";
    let switch = "Or turn Automatic review off.";
    let rule = "Or change the rules that start reviews: Settings › Repos & rules.";
    let both =
        "Or turn Automatic review off and change the rules that start reviews: Settings › Repos & rules.";
    let conn = store::open(&state_dir.db()).unwrap();
    for (on, level, way_out) in [
        (true, "ask", Some(switch)),
        (false, "full", Some(rule)),
        (true, "comments", Some(both)),
        (false, "none", None),
    ] {
        let config = serde_json::json!({
            "sessions": {"cli": "claude"},
            "auto_review": {"on": on},
            "rules": [{"author": "lena", "review_level": level}],
        });
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        Providers::clear_cache();

        Act::lacking(&state_dir);

        let standing: Vec<_> = prw_errors::Record::list(&conn, true)
            .unwrap()
            .into_iter()
            .filter(|record| !record.resolved())
            .map(|record| (record.message, record.fix_hint))
            .collect();
        let expected: Vec<_> = way_out
            .map(|way_out| {
                (
                    "Background reviews cannot start: Claude Code is not installed".to_string(),
                    Some(format!("{install} {way_out}")),
                )
            })
            .into_iter()
            .collect();
        assert_eq!(standing, expected, "{config}");
    }
}
