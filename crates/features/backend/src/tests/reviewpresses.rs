use prw_core::session::{ClientError, Kind, StartError};
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_reviews::{ByHand, Close, ReviewPass};
use prw_sessions::record::Record;
use prw_sessions::Session;
use prw_store::keep;
use prw_store::pass::PassEvent;
use prw_types::SessionId;
use serde_json::{json, Value};

use std::sync::Arc;

use super::{card, gated_counted, Gate, Parts, PressLane, Seed, KEY};
use crate::checker::Checker;
use crate::runtime::AppRuntime;

const SESSION: &str = "rev-1";

#[derive(Clone, Copy)]
enum Pass {
    None,
    Running,
    Paused,
}

#[derive(Clone, Copy)]
enum Held {
    Info,
    End,
    Keys,
}

async fn held_review(
    name: &str,
    held: Held,
    press: fn(&AppRuntime) -> (u16, Value),
) -> (bool, usize, (u16, Value)) {
    let (gate, inside) = Gate::pair();
    let mut parts = Parts::pair(false, |_, _| {});
    let mut first = true;
    let mut once = move || {
        if std::mem::take(&mut first) {
            inside.hold();
        }
    };
    match held {
        Held::Info => {
            parts.sessions.expect_info().returning(move |id| {
                once();
                Err(ClientError::NotRunning(id.to_string()))
            });
        }
        Held::End => {
            parts.sessions.expect_end().returning(move |_| {
                once();
                Ok(())
            });
        }
        Held::Keys => {
            parts.sessions.expect_press().returning(move |_, _| {
                once();
                Ok(())
            });
        }
    }
    quiet_hosts(&mut parts);
    Box::pin(gated_counted(
        name,
        Seed::of(Pr::InReview),
        &gate,
        parts,
        press,
    ))
    .await
}

fn quiet_hosts(parts: &mut Parts) {
    parts
        .sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    parts.sessions.expect_end().returning(|_| Ok(()));
    parts.sessions.expect_press().returning(|_, _| Ok(()));
    parts.sessions.expect_send().returning(|_, _| Ok(()));
    parts
        .sessions
        .expect_start()
        .returning(|id, _, _, _| Err(StartError::EndedAtOnce(id.to_string())));
    parts
        .programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
}

fn with_review(rt: &AppRuntime, pass: Pass) {
    PressLane::on(rt)
        .write(move |ctx| {
            let id: SessionId = SESSION.parse().unwrap();
            let record = Record {
                kind: Kind::Review,
                pr: KEY.into(),
                host: Some(id.clone()),
                since: ctx.now,
                began: ctx.now,
                state: "idle".into(),
                ..Record::new(id)
            };
            Record::claim(ctx.conn, &record, false).unwrap();
            Record::set_state(ctx.conn, &record.id, Session::Idle).unwrap();
            let review = ReviewPass::of(KEY);
            if matches!(pass, Pass::Running | Pass::Paused) {
                review.queue(ctx).unwrap();
                review.advance(ctx, PassEvent::Start, Who::App).unwrap();
                review.started(ctx, SESSION, ByHand::First).unwrap();
            }
            if matches!(pass, Pass::Paused) {
                review.advance(ctx, PassEvent::Pause, Who::You).unwrap();
            }
        })
        .unwrap();
}

fn pressed(
    rt: &AppRuntime,
    pass: Pass,
    button: prw_action::action::ReviewButton<'_>,
) -> (u16, Value) {
    with_review(rt, pass);
    card(rt, prw_action::action::Button::Review(button))
}

fn review_now(rt: &AppRuntime) -> (u16, Value) {
    pressed(
        rt,
        Pass::None,
        prw_action::action::ReviewButton::Now {
            pr: KEY.parse().unwrap(),
            auto: false,
            ask: prw_types::AskFor::Full,
        },
    )
}

fn review_close(rt: &AppRuntime) -> (u16, Value) {
    pressed(
        rt,
        Pass::None,
        prw_action::action::ReviewButton::Close(KEY.parse().unwrap()),
    )
}

async fn not_blocked(name: &str, held: Held, press: fn(&AppRuntime) -> (u16, Value)) {
    let (free, opens, answer) = held_review(name, held, press).await;
    assert!(free, "the writer waited on the session host: {answer:?}");
    assert_eq!(
        opens, 0,
        "press {name} opened {opens} extra DB conn(s): {answer:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_auto_review() {
    not_blocked("review-auto", Held::Info, |rt| {
        pressed(
            rt,
            Pass::None,
            prw_action::action::ReviewButton::AutoReview {
                pr: KEY.parse().unwrap(),
                on: true,
            },
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_order() {
    not_blocked("review-order", Held::Info, |rt| {
        pressed(
            rt,
            Pass::None,
            prw_action::action::ReviewButton::Order {
                keys: Vec::new(),
                reset: true,
                moved: None,
            },
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_at_once() {
    not_blocked("review-at-once", Held::Info, |rt| {
        pressed(
            rt,
            Pass::None,
            prw_action::action::ReviewButton::AtOnce {
                queue: "prs",
                n: Some(1),
                ack: false,
            },
        )
    })
    .await;
}

fn queued(ctx: &mut Ctx, key: &'static str, place: u32) {
    let picture = Picture {
        key: key.into(),
        ..Picture::default()
    };
    keep::Keep::on(ctx.conn)
        .put_picture(PR, key, ctx.now, &serde_json::to_string(&picture).unwrap())
        .unwrap();
    PullRequest::first_seen(ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(ctx, key).unwrap();
    pr.enter(ctx, Pr::InReview, Who::App, "set up").unwrap();
    ReviewPass::of(key).queue(ctx).unwrap();
    let card = json!({"queued": {"place": place, "why": "auto"}});
    keep::Keep::on(ctx.conn)
        .note_put("reviewcard", key, &card.to_string())
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_move() {
    not_blocked("review-move", Held::Info, |rt| {
        with_review(rt, Pass::None);
        PressLane::on(rt)
            .write(|ctx| {
                queued(ctx, "orders#168", 1);
                queued(ctx, "orders#169", 2);
            })
            .unwrap();
        card(
            rt,
            prw_action::action::Button::Review(prw_action::action::ReviewButton::Move {
                key: "orders#169",
                dir: "up",
            }),
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_now() {
    not_blocked("review-now", Held::Info, review_now).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_busy() {
    not_blocked("review-busy", Held::Info, |rt| {
        pressed(
            rt,
            Pass::None,
            prw_action::action::ReviewButton::Busy {
                pr: KEY.parse().unwrap(),
                how: "wait",
                always: false,
            },
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_close() {
    not_blocked("review-close", Held::End, review_close).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_stop() {
    not_blocked("review-stop", Held::End, |rt| {
        pressed(
            rt,
            Pass::Running,
            prw_action::action::ReviewButton::Stop(KEY.parse().unwrap()),
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_pause() {
    not_blocked("review-pause", Held::Keys, |rt| {
        pressed(
            rt,
            Pass::Running,
            prw_action::action::ReviewButton::Pause(KEY.parse().unwrap()),
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_resume() {
    not_blocked("review-resume", Held::Info, |rt| {
        pressed(
            rt,
            Pass::Paused,
            prw_action::action::ReviewButton::Resume {
                pr: KEY.parse().unwrap(),
                force: false,
            },
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_presses_do_not_block_writer_mark_finding() {
    not_blocked("review-mark", Held::Info, |rt| {
        with_review(rt, Pass::None);
        PressLane::on(rt)
            .write(|ctx| {
                let item = PrItem::of(KEY, "f1").of_kind(Some("finding"));
                item.set_detail(ctx.conn, r#"{"title": "a gap"}"#).unwrap();
                let job = PullRequest::load(ctx, KEY).unwrap().into_kept().job;
                item.advance(ctx, ItemEvent::Found, Who::App, &job).unwrap();
                Close::pass_ended(ctx, KEY).unwrap();
            })
            .unwrap();
        card(
            rt,
            prw_action::action::Button::Review(prw_action::action::ReviewButton::MarkFinding {
                pr: KEY.parse().unwrap(),
                id: "f1",
                mark: "done",
                why: "",
            }),
        )
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_resume_stale_writes_nothing() {
    let (gate, inside) = Gate::pair();
    let mut parts = Parts::pair(false, |_, _| {});
    let mut first = true;
    parts.sessions.expect_info().returning(move |id| {
        if std::mem::take(&mut first) {
            inside.hold();
        }
        Err(ClientError::NotRunning(id.to_string()))
    });
    quiet_hosts(&mut parts);
    let lean = super::Lean::start("review-stale", parts).await;
    lean.seed(Pr::InReview).await;
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || with_review(&rt, Pass::Paused))
        .await
        .unwrap();

    let pressed = lean.press(|rt| {
        card(
            rt,
            prw_action::action::Button::Review(prw_action::action::ReviewButton::Resume {
                pr: KEY.parse().unwrap(),
                force: false,
            }),
        )
    });
    gate.wait_inside();
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .write(|ctx| {
                ReviewPass::of(KEY)
                    .advance(ctx, PassEvent::Drop, Who::App)
                    .unwrap();
            })
            .unwrap();
    })
    .await
    .unwrap();
    gate.let_go();
    let answer = pressed.await.unwrap();
    assert_eq!(answer.0, 0, "{answer:?}");
    let message = answer.1["message"].as_str().unwrap_or_default();
    assert!(message.contains("it changed"), "{answer:?}");
    assert_eq!(Checker::opens_for(&lean.runtime.state_dir), 0);
    let rt = Arc::clone(&lean.runtime);
    let (state, goes_on_next) = tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .read(|ctx| {
                let pass = ReviewPass::of(KEY);
                (pass.state(ctx), pass.goes_on_next(ctx))
            })
            .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(state.unwrap().as_deref(), Some("ended"));
    assert!(!goes_on_next.unwrap());
    lean.end().await;
}
