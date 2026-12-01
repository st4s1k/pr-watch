use crate::common::{self, card, drawn_from, picture, saved, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use prw_dev::reader::items::Size;
use prw_dev::Board;

const SIZES: [Size; 4] = [Size::S, Size::M, Size::L, Size::XL];

#[test]
fn a_queue_s_size_letters_stand_in_the_middle_of_their_column() {
    let mut read = saved();
    common::queue(&mut read, "queue", |q| {
        for (i, row) in q.rows.iter_mut().enumerate() {
            row.size = Some(SIZES[i % SIZES.len()]);
            row.building = false;
        }
    });
    let mut h = drawn_from(Board::new(read), WIDE);
    let frame = card(&h, "FEATURES QUEUE").frame;
    let head = h
        .query_all(By::new().label("Size").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .expect("the Size header in the queue")
        .rect();
    let mut seen = vec![];
    for size in SIZES {
        let pills: Vec<_> = h
            .query_all(By::new().label(size.word()).role(Role::Label))
            .map(|n| n.rect())
            .filter(|r| frame.contains(r.center()))
            .collect();
        assert!(!pills.is_empty(), "no {} pill in the queue", size.word());
        for r in &pills {
            assert!(
                (r.center().x - head.center().x).abs() <= 1.0,
                "{} is not in the middle of its column: {r:?} under {head:?}",
                size.word()
            );
        }
        seen.push(pills[0].width());
    }
    assert!(
        seen[3] > seen[0] + 3.0,
        "S and XL pills do not differ: {seen:?}"
    );
    picture(&mut h, "size-centered", Some(frame));
}

#[test]
fn a_size_letter_and_its_priority_tag_stand_in_the_middle_as_one_group() {
    let mut read = saved();
    let row = |size: &str, priority: &str, title: &str| {
        serde_json::json!({
            "day": "2026-11-30", "title": title, "sha": "abc1234", "sonar": "clean",
            "md": "", "size": size, "priority": priority
        })
    };
    read["done"]["queue"] = serde_json::json!({"Ok": [
        row("S", "medium", "Plain small."),
        row("XL", "medium", "Plain extra large."),
        row("S", "high", "Tagged small."),
        row("XL", "urgent", "Tagged extra large."),
    ]});
    let mut h = drawn_from(Board::new(read), WIDE);
    let frame = card(&h, "FEATURES DONE").frame;
    let head = h
        .query_all(By::new().label("Size").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .expect("the Size header in Done")
        .rect();
    let inside = |label: &str| -> Vec<_> {
        h.query_all(By::new().label(label).role(Role::Label))
            .map(|n| n.rect())
            .filter(|r| frame.contains(r.center()))
            .collect()
    };
    for (size, tag) in [("S", "High"), ("XL", "Urgent")] {
        let (size, tag) = (inside(size), inside(tag));
        assert_eq!(tag.len(), 1, "no {tag:?} tag in Done");
        let pair = size
            .iter()
            .find(|r| (r.center().y - tag[0].center().y).abs() < 1.0)
            .unwrap_or_else(|| panic!("no size next to {tag:?}"));
        let middle = pair.min.x.midpoint(tag[0].max.x);
        assert!(
            (middle - head.center().x).abs() <= 1.0,
            "the pair is not in the middle: {pair:?} {tag:?} under {head:?}"
        );
    }
    for r in inside("S").iter().chain(inside("XL").iter()) {
        let tagged = ["High", "Urgent"].iter().any(|t| {
            inside(t)
                .iter()
                .any(|g| (g.center().y - r.center().y).abs() < 1.0)
        });
        if !tagged {
            assert!(
                (r.center().x - head.center().x).abs() <= 1.0,
                "a lone size is not in the middle: {r:?} under {head:?}"
            );
        }
    }
    picture(&mut h, "size-centered-done", Some(frame));
}
