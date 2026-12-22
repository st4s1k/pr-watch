use crate::common;
use crate::paneswidth::{draw_card_high, rich_snapshot};
use eframe::egui::accesskit::Role;
use eframe::egui::{Rect, Shape};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::panes::{ActivityTab, DevCard};
use prw_dev::reader::items::Kind;
use prw_dev::reader::parked::ParkedRow;
use prw_dev::reader::queue::QueueRow;
use prw_dev::Board;
use serde_json::{json, Value};

const HIGH: f32 = 2600.0;

pub fn queued(id: &str, picture: bool) -> QueueRow {
    QueueRow {
        id: id.into(),
        title: format!("A long title of the waiting item {id} that takes the room there is"),
        kind: Some(if picture { Kind::Behaviour } else { Kind::Bug }),
        picture: if picture {
            vec!["queue/pictures/one.png".into()]
        } else {
            vec![]
        },
        drawn: picture,
        ..QueueRow::default()
    }
}

fn parked(id: &str, why: &str) -> Value {
    json!(ParkedRow {
        title: format!("A long title of the parked item {id} that takes the room there is"),
        day: "12-19 10:00".into(),
        why: why.into(),
        file: format!("parked/app/{id}.json"),
        md: String::new(),
        cut: None,
        size: None,
        kind: None,
        model: None,
        effort: None,
        estimate: None,
        unknown_why: None,
    })
}

pub fn lanes(width: f32, change: impl FnOnce(&mut Value)) -> Harness<'static, Board> {
    let mut read = rich_snapshot(None);
    for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
        common::queue(&mut read, key, |q| q.rows.clear());
        read["parked"][key] = json!({"rows": []});
    }
    change(&mut read);
    let mut b = Board::new(read);
    b.folded.clear();
    draw_card_high(DevCard::Lanes, width, HIGH, b)
}

pub fn with_queue(rows: &[QueueRow]) -> impl FnOnce(&mut Value) + '_ {
    move |read| common::queue(read, "queue", |q| q.rows = rows.to_vec())
}

pub struct Shown {
    pub words: String,
    pub seen: Rect,
    pub cut: bool,
}

pub fn all_shown(h: &Harness<'static, Board>) -> Vec<Shown> {
    fn walk(shape: &Shape, clip: Rect, out: &mut Vec<Shown>) {
        match shape {
            Shape::Text(t) => {
                let whole = t.galley.rect.translate(t.pos.to_vec2());
                let seen = whole.intersect(clip);
                out.push(Shown {
                    words: t.galley.text().to_string(),
                    seen,
                    cut: t.galley.elided || seen.width() < whole.width() - 1.0,
                });
            }
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for clipped in &h.output().shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out
}

fn shown(h: &Harness<'static, Board>, words: &str) -> Vec<Shown> {
    let mut out = all_shown(h);
    out.retain(|s| s.words == words);
    assert!(!out.is_empty(), "{words} is not drawn");
    out
}

fn buttons(h: &Harness<'static, Board>, words: &str) -> Vec<Rect> {
    h.query_all_by_role_and_label(Role::Button, words)
        .map(|n| n.rect())
        .collect()
}

#[test]
fn a_row_with_buttons_keeps_its_words_under_the_same_head() {
    let rows = [queued("with-picture", true), queued("without-one", false)];
    let h = lanes(1600.0, with_queue(&rows));
    let head = shown(&h, "Kind")[0].seen.center().x;
    for word in ["behaviour", "bug"] {
        let at = shown(&h, word)
            .iter()
            .map(|s| s.seen)
            .max_by(|a, b| a.left().total_cmp(&b.left()))
            .unwrap()
            .center()
            .x;
        assert!(
            (at - head).abs() <= 1.5,
            "{word} stands at {at}, its head at {head}"
        );
    }
}

#[test]
fn the_buttons_of_a_table_stand_in_one_column() {
    let h = lanes(1600.0, |read| {
        read["parked"]["queue"] = json!({"rows": [
            parked("one", "waits"),
            parked("two", "waits for the maintainer and a long story after it, much longer"),
            parked("three", ""),
        ]});
    });
    let all = buttons(&h, "Discuss");
    assert_eq!(all.len(), 3);
    for b in &all {
        assert!((b.left() - all[0].left()).abs() < 0.1, "{all:?}");
    }
}

#[test]
fn a_narrow_table_still_shows_every_button_whole() {
    for width in [320.0, 400.0, 480.0, 700.0, 1100.0] {
        let h = lanes(width, |read| {
            with_queue(&[queued("with-picture-item", true)])(read);
            read["parked"]["queue"] =
                json!({"rows": [parked("parked-one-item", "waits for the maintainer")]});
        });
        for (words, count) in [("Open picture", 1), ("Discuss", 2)] {
            let all = buttons(&h, words);
            assert_eq!(all.len(), count, "{words} at {width}");
            for b in all {
                assert!(b.right() <= width - 8.0, "{words} at {width} ends at {b:?}");
            }
        }
    }
}

#[test]
fn a_head_and_a_short_word_are_whole_or_left_out() {
    let short = [
        "When",
        "Commit",
        "abc1234",
        "def5678",
        "Priority",
        "Kind",
        "behaviour",
        "bug",
    ];
    for width in [400.0, 480.0, 560.0, 700.0] {
        let h = lanes(width, |read| {
            with_queue(&[queued("with-picture-item", true), queued("bug-0001", false)])(read);
        });
        let all = all_shown(&h);
        for words in ["When", "Commit", "abc1234"] {
            assert!(all.iter().any(|s| s.words == words), "{words} at {width}");
        }
        for s in all.iter().filter(|s| short.contains(&s.words.as_str())) {
            assert!(!s.cut, "{} at {width} is cut to {:?}", s.words, s.seen);
        }
    }
}

#[test]
fn a_time_is_whole_or_only_its_day() {
    for width in [480.0, 600.0, 650.0, 700.0, 750.0, 800.0] {
        let h = lanes(width, |read| {
            read["parked"]["queue"] = json!({"rows": [parked("a-parked-item-with-a-long-name", "waits for the maintainer to choose")]});
        });
        let whens: Vec<_> = all_shown(&h)
            .into_iter()
            .filter(|s| s.words.starts_with("12-19"))
            .collect();
        assert!(!whens.is_empty(), "no time at {width}");
        for when in whens {
            assert!(!when.cut, "{} is cut at {width}", when.words);
        }
    }
}

fn words_of(h: &Harness<'static, Board>) -> Vec<String> {
    all_shown(h).into_iter().map(|s| s.words).collect()
}

#[test]
fn a_queue_that_was_not_read_never_says_it_is_empty() {
    let empty = lanes(1100.0, |_| {});
    assert!(words_of(&empty).contains(&"Nothing queued.".to_string()));
    let unread = lanes(1100.0, |read| {
        for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
            common::queue(read, key, |q| {
                q.bad = vec!["the queue folder is not read".into()];
            });
        }
    });
    let words = words_of(&unread);
    assert!(words.contains(&"the queue folder is not read".to_string()));
    assert!(!words.contains(&"Nothing queued.".to_string()));
}

#[test]
fn released_without_a_release_speaks_of_releases() {
    let mut read = rich_snapshot(None);
    read["releases"]["rows"] = json!([]);
    let mut b = Board::new(read);
    b.activity_tab = ActivityTab::Released;
    let words = words_of(&draw_card_high(DevCard::BuildActivity, 480.0, HIGH, b));
    assert!(words.contains(&"No releases yet.".to_string()), "{words:?}");
    assert!(!words.contains(&"Nothing queued.".to_string()));
}
