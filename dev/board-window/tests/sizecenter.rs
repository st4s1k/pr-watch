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
            "day": "2026-11-30", "title": title, "sha": "abc1234",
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

#[test]
fn queue_done_and_parked_follow_one_alignment_rule() {
    use prw_dev::reader::estimate::{CostUnit, Estimate};
    use prw_dev::reader::items::{Kind, Priority};
    use prw_dev::reader::sources::Step;

    let mut read = saved();
    common::queue(&mut read, "queue", |q| {
        q.rows = vec![
            prw_dev::reader::queue::QueueRow {
                n: 1,
                id: "q-one".into(),
                title: "Queue aligned item".into(),
                size: Some(Size::S),
                kind: Some(Kind::Feature),
                priority: Priority::High,
                model: Some("sonnet".into()),
                effort: Some("low".into()),
                estimate: Some(Estimate {
                    source: Step::Subscription,
                    unit: CostUnit::ClaudeWeekPct,
                    value: Some(0.3),
                    has_fallback: false,
                }),
                ..Default::default()
            },
            prw_dev::reader::queue::QueueRow {
                n: 2,
                id: "q-two".into(),
                title: "Second queue item".into(),
                size: Some(Size::XL),
                kind: Some(Kind::Bug),
                priority: Priority::Medium,
                model: Some("opus".into()),
                effort: Some("high".into()),
                estimate: Some(Estimate {
                    source: Step::Subscription,
                    unit: CostUnit::ClaudeWeekPct,
                    value: Some(2.4),
                    has_fallback: false,
                }),
                ..Default::default()
            },
        ];
    });
    read["done"]["queue"] = serde_json::json!({"Ok": [{
        "day": "12-03 10:00",
        "title": "Done aligned item",
        "sha": "abc1234",
        "md": "",
        "size": "M",
        "priority": "medium",
        "model": "sonnet",
        "effort": "medium",
        "cost": {"source": "Subscription", "unit": "ClaudeWeekPct", "value": 0.4},
        "cost_is_estimate": false
    }]});
    read["parked"]["queue"] = serde_json::json!({"rows": [{
        "day": "12-03 09:00",
        "title": "Parked aligned item",
        "why": "waits for your answer",
        "file": "parked/app/p-one.json",
        "size": "L",
        "model": "sonnet",
        "effort": "high",
        "estimate": {"source": "Subscription", "unit": "ClaudeWeekPct", "value": 1.1}
    }], "bad": []});

    let h = drawn_from(Board::new(read), WIDE);
    let find_head = |frame: eframe::egui::Rect, label: &str| {
        h.query_all(By::new().label(label).role(Role::Button))
            .find(|n| frame.contains(n.rect().center()))
            .unwrap_or_else(|| panic!("no header {label}"))
            .rect()
    };
    let find_cell = |frame: eframe::egui::Rect, label: &str| {
        h.query_all(By::new().label(label).role(Role::Label))
            .find(|n| frame.contains(n.rect().center()))
            .unwrap_or_else(|| panic!("no cell {label}"))
            .rect()
    };

    let q_frame = card(&h, "FEATURES QUEUE").frame;
    for (head, cell) in [
        ("Priority", "High"),
        ("Size", "S"),
        ("Model", "sonnet"),
        ("Effort", "low"),
        ("Kind", "feature"),
    ] {
        let (hr, cr) = (find_head(q_frame, head), find_cell(q_frame, cell));
        assert!(
            (hr.center().x - cr.center().x).abs() <= 1.0,
            "QUEUE {head}/{cell} not centered: {hr:?} vs {cr:?}"
        );
    }
    let (est_h, est_c) = (find_head(q_frame, "Est."), find_cell(q_frame, "~0.3 %"));
    assert!(
        (est_h.max.x - est_c.max.x).abs() <= 1.5,
        "QUEUE Est. not right-aligned: {est_h:?} vs {est_c:?}"
    );
    let (title_h, title_c) = (
        find_head(q_frame, "Title"),
        find_cell(q_frame, "Second queue item"),
    );
    assert!(
        (title_h.min.x - title_c.min.x).abs() <= 1.5,
        "QUEUE Title not left-aligned: {title_h:?} vs {title_c:?}"
    );

    let d_frame = card(&h, "FEATURES DONE").frame;
    for (head, cell) in [("Size", "M"), ("Model", "sonnet"), ("Effort", "medium")] {
        let (hr, cr) = (find_head(d_frame, head), find_cell(d_frame, cell));
        assert!(
            (hr.center().x - cr.center().x).abs() <= 1.0,
            "DONE {head}/{cell} not centered: {hr:?} vs {cr:?}"
        );
    }
    assert!(
        h.query_all(By::new().label("Sonar").role(Role::Button))
            .all(|n| !d_frame.contains(n.rect().center())),
        "DONE card must not draw a Sonar header"
    );
    let (commit_h, commit_c) = (find_head(d_frame, "Commit"), find_cell(d_frame, "abc1234"));
    assert!(
        (commit_h.min.x - commit_c.min.x).abs() <= 1.5,
        "DONE Commit/abc1234 not aligned: {commit_h:?} vs {commit_c:?}"
    );
    let (used_h, used_c) = (find_head(d_frame, "Used"), find_cell(d_frame, "0.4 %"));
    assert!(
        (used_h.max.x - used_c.max.x).abs() <= 1.5,
        "DONE Used not right-aligned: {used_h:?} vs {used_c:?}"
    );
    let (dt_h, dt_c) = (
        find_head(d_frame, "Title"),
        find_cell(d_frame, "Done aligned item"),
    );
    assert!(
        (dt_h.min.x - dt_c.min.x).abs() <= 1.5,
        "DONE Title not left-aligned: {dt_h:?} vs {dt_c:?}"
    );

    let p_frame = card(&h, "FEATURES PARKED").frame;
    for (head, cell) in [("Model", "sonnet"), ("Effort", "high")] {
        let (hr, cr) = (find_head(p_frame, head), find_cell(p_frame, cell));
        assert!(
            (hr.center().x - cr.center().x).abs() <= 1.0,
            "PARKED {head}/{cell} not centered: {hr:?} vs {cr:?}"
        );
    }
    let (pe_h, pe_c) = (find_head(p_frame, "Est."), find_cell(p_frame, "~1.1 %"));
    assert!(
        (pe_h.max.x - pe_c.max.x).abs() <= 1.5,
        "PARKED Est. not right-aligned: {pe_h:?} vs {pe_c:?}"
    );
    let (pt_h, pt_c) = (
        find_head(p_frame, "Title"),
        find_cell(p_frame, "Parked aligned item"),
    );
    assert!(
        (pt_h.min.x - pt_c.min.x).abs() <= 1.5,
        "PARKED Title not left-aligned: {pt_h:?} vs {pt_c:?}"
    );
}
