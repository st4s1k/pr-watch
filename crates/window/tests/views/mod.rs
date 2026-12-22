mod chat;
#[cfg(feature = "dev")]
mod developer;
mod dialogs;
mod fault;
mod frame;
mod group;
mod mine;
mod reviews;
mod rules;
mod settings;
mod tickets;
mod tools;
mod usage;
mod view;
mod world;

use eframe::egui::{self, pos2, Pos2, Rect};
use egui_kittest::Harness;
use fault::{Fault, Found, Known, Place};
use group::{Group, Wanted};
use prw_window::pane::Pane;
use std::path::PathBuf;
use view::{Face, Fill, View};

const SMALL: egui::Vec2 = egui::vec2(300.0, 200.0);

fn groups() -> Vec<Group> {
    vec![
        mine::group(),
        reviews::group(),
        tickets::group(),
        chat::group(),
        tools::group(),
        usage::group(),
        frame::group(),
        settings::group(),
        rules::group(),
        dialogs::group(),
        #[cfg(feature = "dev")]
        developer::group(),
    ]
}

#[test]
fn views_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES").map(PathBuf::from) else {
        return;
    };
    let wanted = Wanted::asked();
    let panicked: Vec<String> = groups()
        .iter()
        .flat_map(|group| group.draw(&folder, &wanted))
        .collect();
    assert!(
        panicked.is_empty(),
        "these views panicked, the rest are drawn:\n{}",
        panicked.join("\n")
    );
}

fn two_texts(first: Pos2, second: Pos2) -> Vec<Fault> {
    let mut window =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, Face::Bundled.setup())
            .with_size(SMALL)
            .build_ui(move |ui| {
                for (text, at) in [("first words", first), ("second words", second)] {
                    ui.painter().text(
                        at,
                        egui::Align2::LEFT_TOP,
                        text,
                        egui::FontId::default(),
                        egui::Color32::WHITE,
                    );
                }
            });
    window.run_steps(2);
    faults_in_small(&window)
}

fn faults_in_small(window: &Harness<'static>) -> Vec<Fault> {
    View::faults_in(window, Rect::from_min_size(Pos2::ZERO, SMALL))
}

#[test]
fn two_texts_painted_on_each_other_are_a_fault() {
    let overlap = Fault::Overlap {
        first: "first words".into(),
        second: "second words".into(),
    };
    assert_eq!(two_texts(pos2(10.0, 10.0), pos2(20.0, 12.0)), vec![overlap]);
}

#[test]
fn a_text_past_the_right_edge_is_a_fault() {
    let out = Fault::RunsOut {
        text: "second words".into(),
    };
    assert_eq!(two_texts(pos2(10.0, 10.0), pos2(280.0, 60.0)), vec![out]);
}

#[test]
fn two_texts_with_room_are_no_fault() {
    assert_eq!(two_texts(pos2(10.0, 10.0), pos2(10.0, 60.0)), Vec::new());
}

const KNOWN: &[Known] = &[
    Known::overlap("list", Fill::Long, 480, "first words", "second words"),
    Known::runs_out("list", Fill::Full, 700, "far words"),
];

fn found(fill: Fill, width: u16, fault: Fault) -> Found {
    let view = "list";
    Found {
        place: Place { view, fill, width },
        fault,
    }
}

fn known_faults() -> [Found; 2] {
    [
        found(
            Fill::Long,
            480,
            Fault::Overlap {
                first: "first words".into(),
                second: "second words".into(),
            },
        ),
        found(
            Fill::Full,
            700,
            Fault::RunsOut {
                text: "far words".into(),
            },
        ),
    ]
}

#[test]
fn faults_that_each_have_a_known_row_pass() {
    assert_eq!(Known::compare(KNOWN, &known_faults()), Ok(()));
}

#[test]
fn a_known_row_that_no_longer_happens_fails() {
    let [overlap, _] = known_faults();
    let said = Known::compare(KNOWN, &[overlap]).unwrap_err();
    assert!(said.contains("no longer happen"), "{said}");
    assert!(said.contains("far"), "{said}");
    assert!(!said.contains("second"), "{said}");
}

#[test]
fn a_fault_at_another_width_than_its_known_row_fails() {
    let [overlap, out] = known_faults();
    let wider = found(Fill::Long, 1100, overlap.fault.clone());
    let said = Known::compare(KNOWN, &[overlap, out, wider]).unwrap_err();
    assert!(
        said.contains(
            r#"Known::overlap("list", Fill::Long, 1100, "first words", "second words"),"#
        ),
        "{said}"
    );
}

fn many_faults(count: usize) -> Vec<Found> {
    (0..count)
        .map(|at| {
            let text = format!("text {at}");
            found(Fill::Full, 480, Fault::RunsOut { text })
        })
        .collect()
}

#[test]
fn a_row_with_a_count_fails_on_one_more_and_on_one_fewer() {
    let known = [Known::many_run_out("list", Fill::Full, 480, 12)];
    assert_eq!(Known::compare(&known, &many_faults(12)), Ok(()));
    for now in [11, 13] {
        let said = Known::compare(&known, &many_faults(now)).unwrap_err();
        let row = format!(r#"Known::many_run_out("list", Fill::Full, 480, {now}),"#);
        assert!(said.contains(&row), "{said}");
    }
}

#[test]
fn a_row_with_a_count_whose_faults_are_all_gone_is_to_be_deleted() {
    let known = [Known::many_overlap("list", Fill::Full, 480, 12)];
    let said = Known::compare(&known, &[]).unwrap_err();
    assert!(said.contains("no longer happen"), "{said}");
}

#[test]
fn a_row_with_a_count_holds_no_fault_of_another_kind() {
    let known = [Known::many_run_out("list", Fill::Full, 480, 12)];
    let overlap = Fault::Overlap {
        first: "first".into(),
        second: "second".into(),
    };
    let panicked = Fault::Panicked {
        why: "no node".into(),
    };
    for other in [overlap, panicked] {
        let mut faults = many_faults(12);
        faults.push(found(Fill::Full, 480, other));
        let said = Known::compare(&known, &faults).unwrap_err();
        assert!(said.contains("1 new faults"), "{said}");
    }
}

#[test]
fn a_known_row_holds_no_fault_whose_text_only_begins_alike() {
    let [overlap, out] = known_faults();
    let longer = Fault::RunsOut {
        text: "far words too".into(),
    };
    let faults = [overlap, out, found(Fill::Full, 700, longer)];
    let said = Known::compare(KNOWN, &faults).unwrap_err();
    assert!(said.contains("1 new faults"), "{said}");
}

#[test]
#[should_panic(expected = "checks nothing")]
fn a_group_with_no_view_in_a_state_fails_the_check_of_that_state() {
    let full = View::of("list", Pane::List).fills(&[Fill::Full]);
    let group = Group {
        name: "lists",
        views: vec![full],
        known: &[],
    };
    group.check(Fill::Long);
}
