// The stuck state in the header bar (the maintainer, 2026-10-30: "this could be in the top thingy where Live is"): a
// check and "Nothing stuck", or a red-outlined "N stuck" button whose popup lists the sentences; right to left the
// header reads Live, the load, the stuck state. The row under Runners is gone. A narrow window drops "follows changes",
// the subtitle, "· N cores" and the time, in that order.
mod common;
use common::{card, click, drawn_from, settle, texts_and_dots, Text, H};

use board_window::header::fit;
use board_window::{saved, Board};
use eframe::egui::{pos2, Event, Modifiers, PointerButton, Pos2, Rect};
use serde_json::json;

const ONE: &str = "Runner stopped by a failed ship";

fn with_stuck(stuck: serde_json::Value, width: f32) -> H {
    let mut r = saved();
    r["stuck"] = stuck;
    drawn_from(Board::new(r), width)
}

/// The texts above the Runners card: the header bar's
fn header(h: &H) -> Vec<Text> {
    let top = card(h, "RUNNERS").frame.min.y;
    texts_and_dots(h).0.into_iter().filter(|t| t.rect.max.y <= top).collect()
}

fn click_at(h: &mut H, pos: Pos2) {
    h.hover_at(pos);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    settle(h);
}

fn find<'a>(all: &'a [Text], words: &str) -> Option<&'a Text> {
    all.iter().find(|t| t.words.contains(words))
}

fn shown(all: &[Text], words: &str) -> usize {
    all.iter().filter(|t| t.words.contains(words)).count()
}

#[test]
fn nothing_stuck_is_in_the_header_and_not_under_runners() {
    let h = with_stuck(json!([]), 1100.0);
    let all = texts_and_dots(&h).0;
    assert_eq!(shown(&all, "Nothing stuck"), 1, "Nothing stuck is not shown once");
    let head = header(&h);
    let stuck = find(&head, "Nothing stuck").expect("Nothing stuck is not in the header");
    let (load, live) = (find(&head, "Load").expect("no load"), find(&head, "Live").expect("no Live"));
    assert!(stuck.rect.max.x <= load.rect.min.x, "the stuck state is not left of the load");
    assert!(load.rect.min.x <= live.rect.min.x, "the load is not left of Live");
}

#[test]
fn one_stuck_is_a_button_whose_popup_says_it() {
    let mut h = with_stuck(json!([ONE]), 1100.0);
    let all = texts_and_dots(&h).0;
    assert_eq!(shown(&all, "Nothing stuck"), 0);
    assert!(find(&header(&h), "1 stuck").is_some(), "no 1 stuck in the header");
    assert_eq!(shown(&texts_and_dots(&h).0, ONE), 0, "the sentence shows before the click");
    click(&mut h, "1 stuck", 0);
    assert_eq!(shown(&texts_and_dots(&h).0, ONE), 1, "the popup does not say the sentence");
    click_at(&mut h, pos2(10.0, 600.0)); // a click outside closes the popup
    assert_eq!(shown(&texts_and_dots(&h).0, ONE), 0, "the popup stays open");
}

#[test]
fn several_stuck_list_one_line_each() {
    let mut h = with_stuck(json!(["First thing", {"title": "Second thing"}, "Third thing"]), 1100.0);
    assert!(find(&header(&h), "3 stuck").is_some(), "no 3 stuck in the header");
    click(&mut h, "3 stuck", 0);
    let all = texts_and_dots(&h).0;
    for s in ["First thing", "Second thing", "Third thing"] {
        assert_eq!(shown(&all, s), 1, "{s} is not listed once");
    }
}

#[test]
fn the_header_drops_its_parts_in_order() {
    // keep order: time, cores, subtitle, follows changes; the last goes first
    let mut before = [true; 4];
    for w in [1100.0, 700.0, 520.0, 420.0] {
        let h = with_stuck(json!(["a", "b", "c"]), w);
        let head = header(&h);
        for words in ["pr-watch dev", "3 stuck", "Load", "Live"] {
            assert!(find(&head, words).is_some(), "{words} is missing at {w}");
        }
        for t in &head {
            assert!(t.rect.min.x >= 0.0 && t.rect.max.x <= w, "{} is outside the window at {w}", t.words);
        }
        for (i, a) in head.iter().enumerate() {
            for b in &head[i + 1..] {
                let both = Rect::intersect(a.rect.shrink(0.5), b.rect.shrink(0.5));
                assert!(both.width() <= 0.0 || both.height() <= 0.0, "{} and {} overlap at {w}", a.words, b.words);
            }
        }
        let now = [
            find(&head, "05:58").is_some(),
            find(&head, "cores").is_some(),
            find(&head, "What the development flow runs").is_some(),
            find(&head, "follows changes").is_some(),
        ];
        println!("{w}: time {} cores {} subtitle {} follows {}", now[0], now[1], now[2], now[3]);
        assert!(now.iter().skip_while(|k| **k).all(|k| !*k), "{now:?} at {w} is not a prefix of the keep order");
        for i in 0..4 {
            assert!(!now[i] || before[i], "part {i} is back at {w}");
        }
        if w == 1100.0 {
            assert_eq!(now, [true; 4], "a wide window drops something");
        }
        before = now;
    }
}

#[test]
fn fit_drops_follows_first_then_subtitle_cores_time() {
    let parts = [40.0, 50.0, 200.0, 100.0]; // time, cores, subtitle, follows
    let all = 300.0 + 390.0 + 4.0 * 8.0; // fixed + parts + their spacing
    assert_eq!(fit(all, 300.0, parts), [true; 4]);
    assert_eq!(fit(all - 1.0, 300.0, parts), [true, true, true, false]);
    assert_eq!(fit(all - 100.0 - 8.0 - 1.0, 300.0, parts), [true, true, false, false]);
    assert_eq!(fit(100.0, 300.0, parts), [false; 4]);
}
