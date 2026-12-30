use super::*;
use crate::sessionworld::{World, KEY, NOW};
use prw_pr::debate::UNREAD;
use prw_pr::engine::Beats;
use prw_pr::picture::{Picture, Said};
use prw_store::pass::def;
use prw_types::clock;

#[test]
fn the_table_is_whole() {
    table().check().unwrap();
}

#[test]
fn the_pass_limits() {
    let settings = prw_core::config::Settings::from(serde_json::json!({}));
    let minutes = |state| def(state).minutes(&settings);
    assert_eq!(
        minutes(Pass::Queued),
        None,
        "a queued pass may wait for a hold"
    );
    assert_eq!(minutes(Pass::Running), Some(30), "the setting's minutes");
    assert_eq!(minutes(Pass::Paused), Some(15));
}

const STARTED: i64 = NOW + 12;

fn with_words(mine: bool, times: &[i64]) -> Picture {
    Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        mine,
        said: times
            .iter()
            .map(|at| Said {
                by: "ann".into(),
                at: clock::stamp(*at),
                kind: "comment".into(),
                ..Said::default()
            })
            .collect(),
        ..Picture::default()
    }
}

fn start_late(w: &mut World) {
    w.ctx(|_, _, _, ctx| {
        ctx.now = STARTED;
        ReviewPass::of(KEY).started(ctx, "s1", ByHand::No).unwrap();
    });
}

fn mark_at(w: &World) -> String {
    let kept = keep::Keep::on(&w.conn).note_get(PASS_MARK, KEY).unwrap();
    serde_json::from_str::<Mark>(&kept.unwrap()).unwrap().at
}

fn news(w: &mut World) -> Vec<String> {
    w.ctx(|_, _, _, ctx| ctx.picture(KEY).unwrap().news())
}

#[test]
fn a_word_written_between_the_read_and_the_start_is_news() {
    let mut w = World::new("word-in-the-gap");
    w.picture(&with_words(false, &[]));
    start_late(&mut w);
    w.picture(&with_words(false, &[NOW + 5]));
    assert_eq!(news(&mut w), ["ann"], "the mark is at {}", mark_at(&w));
}

#[test]
fn a_word_in_the_picture_the_pass_started_from_is_no_news() {
    let mut w = World::new("word-known");
    w.picture(&with_words(false, &[NOW - 5]));
    start_late(&mut w);
    assert_eq!(news(&mut w), Vec::<String>::new());
}

#[test]
fn a_picture_read_after_the_start_marks_the_start() {
    let mut w = World::new("read-later");
    w.picture(&with_words(false, &[]));
    w.ctx(|_, _, _, ctx| {
        ctx.now = NOW - 3;
        ReviewPass::of(KEY).started(ctx, "s1", ByHand::No).unwrap();
    });
    assert_eq!(mark_at(&w), clock::stamp(NOW - 3));
}

#[test]
fn a_pass_on_your_own_pr_marks_its_start_and_has_read_the_answers_before_it() {
    let mut w = World::new("own-pr");
    w.picture(&with_words(true, &[]));
    let answers = [("f1", NOW + 5), ("f2", STARTED + 1)];
    for (item, at) in answers {
        keep::Keep::on(&w.conn)
            .note_put(UNREAD, &format!("{KEY}/{item}"), &clock::stamp(at))
            .unwrap();
    }
    start_late(&mut w);
    assert_eq!(mark_at(&w), clock::stamp(STARTED));
    w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).ended_on(ctx, "abc1230").unwrap());
    let unread = keep::Keep::on(&w.conn)
        .notes_under(UNREAD, &format!("{KEY}/"))
        .unwrap();
    assert_eq!(
        unread,
        [(format!("{KEY}/f2"), clock::stamp(STARTED + 1))],
        "only the answer given after the start waits"
    );
}

#[test]
fn a_pr_with_no_kept_picture_marks_the_start() {
    let mut w = World::new("no-picture");
    start_late(&mut w);
    assert_eq!(mark_at(&w), clock::stamp(STARTED));
}

#[test]
fn the_end_of_a_review_beats_its_pr_and_a_failed_post_does_not() {
    let mut w = World::new("end-beats");
    let ended = NOW + 40 * 60;
    let pass = ReviewPass::of(KEY);
    w.ctx(|_, _, _, ctx| {
        for (event, who, at) in [
            (PassEvent::Queue, Who::App, NOW),
            (PassEvent::Start, Who::App, NOW),
            (PassEvent::End, Who::Session("s1"), ended),
        ] {
            ctx.now = at;
            pass.advance(ctx, event, who).unwrap();
        }
    });
    assert_eq!(Beats::new(&w.conn).of_owner(KEY), ended);

    w.ctx(|_, _, _, ctx| {
        ctx.now = ended + 5 * 60;
        for event in [PassEvent::Take, PassEvent::Fail] {
            let version = pass.version(ctx).unwrap();
            pass.receipt(ctx, event, version, "refused").unwrap();
        }
    });
    assert_eq!(Beats::new(&w.conn).of_owner(KEY), ended);
}

const RESUMED: i64 = NOW + 60;
const OVER_BEFORE: Option<(&str, i64)> = Some(("ended", RESUMED - 1));

fn lost_while_you_paused(
    name: &str,
    moves: &[(PassEvent, Who)],
    session: Option<(&str, i64)>,
) -> bool {
    let mut w = World::new(name);
    w.picture(&with_words(false, &[]));
    w.running("s1");
    let session = session
        .map(|(state, event_at)| w.live("s1", prw_core::session::Kind::Review, state, event_at));
    w.ctx(|_, _, _, ctx| {
        ctx.now = RESUMED;
        let pass = ReviewPass::of(KEY);
        for (event, who) in moves {
            pass.advance(ctx, *event, *who).unwrap();
        }
        pass.lost_while_you_paused(ctx, session.as_ref()).unwrap()
    })
}

#[test]
fn only_a_session_over_before_the_end_of_your_pause_was_lost_in_it() {
    const YOURS: &[(PassEvent, Who)] =
        &[(PassEvent::Pause, Who::You), (PassEvent::Resume, Who::App)];
    const APPS: &[(PassEvent, Who)] =
        &[(PassEvent::Pause, Who::App), (PassEvent::Resume, Who::You)];
    const APPS_AFTER_YOURS: &[(PassEvent, Who)] = &[
        (PassEvent::Pause, Who::You),
        (PassEvent::Resume, Who::You),
        (PassEvent::Pause, Who::App),
        (PassEvent::Resume, Who::App),
    ];
    const NOT_RESUMED: &[(PassEvent, Who)] = &[(PassEvent::Pause, Who::You)];
    const STARTED_ANEW: &[(PassEvent, Who)] = &[
        (PassEvent::Pause, Who::You),
        (PassEvent::Resume, Who::You),
        (PassEvent::Hung, Who::App),
        (PassEvent::Again, Who::App),
    ];
    let cases = [
        ("over-before", YOURS, OVER_BEFORE, true),
        ("over-at-resume", YOURS, Some(("ended", RESUMED)), true),
        ("record-gone", YOURS, None, true),
        ("over-after", YOURS, Some(("ended", RESUMED + 1)), false),
        ("lives", YOURS, Some(("working", RESUMED - 1)), false),
        ("app-paused", APPS, OVER_BEFORE, false),
        ("app-paused-last", APPS_AFTER_YOURS, OVER_BEFORE, false),
        ("not-resumed", NOT_RESUMED, OVER_BEFORE, false),
        ("started-anew", STARTED_ANEW, OVER_BEFORE, false),
        ("never-paused", &[], OVER_BEFORE, false),
    ];
    for (name, moves, session, lost) in cases {
        assert_eq!(lost_while_you_paused(name, moves, session), lost, "{name}");
    }
}

#[test]
fn completing_a_review_pass_settles_a_teammate_pr_parked_in_your_call() {
    let mut w = World::new("pass-settle-your-call");
    w.picture(&with_words(false, &[]));
    w.running("s1");
    w.conn
        .write(|tx| {
            tx.exec(
                "UPDATE states SET state = 'your_call', why = ?1 WHERE tbl = 'pr' AND key = ?2",
                [
                    "read again at its limit: GitHub says Waits for approval",
                    KEY,
                ],
            )
        })
        .unwrap();
    w.ctx(|_, _, _, ctx| {
        ReviewPass::of(KEY).settle(ctx, "s1", "abc1230").unwrap();
    });
    let state = w.ctx(|_, _, _, ctx| PullRequest::load(ctx, KEY).unwrap().state());
    assert_eq!(state, prw_pr::pr::Pr::WaitsForApproval);
}
