use eframe::egui::{
    self, accesskit::Role, Align, Button, Event, Id, IdSalt, Key, Modifiers, MouseWheelSource,
    MouseWheelUnit, Rect, TouchPhase, Ui,
};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::longlist::LongList;
use std::collections::{BTreeMap, BTreeSet};

const COUNT: usize = 500;
const WIDE: f32 = 300.0;
const VIEW: f32 = 200.0;
const FOLD: f32 = 60.0;
const WHEEL: f32 = 5.0;
const SPACING: f32 = 3.0;
const BOX: f32 = 40.0;

struct Frame {
    view: Rect,
    rows: BTreeMap<usize, Rect>,
}

impl Frame {
    fn new() -> Frame {
        Frame {
            view: Rect::NOTHING,
            rows: BTreeMap::new(),
        }
    }
}

struct Rows {
    height: fn(usize) -> f32,
    to: Option<f32>,
    reveal: Option<usize>,
    open: Option<usize>,
    opens_on_focus: Option<usize>,
    ids: BTreeMap<usize, Id>,
    ask_focus: Option<usize>,
    focused: Option<usize>,
    frame: Frame,
    seen: BTreeSet<usize>,
    content: f32,
    text: Option<String>,
    known: bool,
}

impl Rows {
    fn show(&mut self, ui: &mut Ui) {
        let mut area = LongList::area().id_salt("rows").auto_shrink([false, false]);
        if let Some(to) = self.to.take() {
            area = area.vertical_scroll_offset(to);
        }
        if self.text.is_some() {
            area = area.max_height(ui.available_height() - BOX);
        }
        let reveal = self.reveal.take();
        let mut frame = Frame::new();
        self.focused = None;
        let output = area.show(ui, |ui| {
            frame.view = ui.clip_rect();
            let height = self.height;
            let known = |at| height(at);
            let list = LongList::new("rows", "Rows", "row").reveal(reveal);
            let list = if self.known { list.known(&known) } else { list };
            list.show(ui, COUNT, IdSalt::new, |ui, at| {
                let fold = if self.opens(ui, at) { FOLD } else { 0.0 };
                let size = [ui.available_width(), (self.height)(at) + fold];
                let response = ui.add_sized(size, Button::new(format!("Row {at}")));
                if self.ask_focus == Some(at) {
                    response.request_focus();
                    self.ask_focus = None;
                }
                if response.has_focus() {
                    self.focused = Some(at);
                }
                if reveal == Some(at) {
                    response.scroll_to_me(Some(Align::Center));
                }
                self.ids.insert(at, response.id);
                frame.rows.insert(at, response.rect);
            });
        });
        self.content = output.content_size.y;
        self.seen.extend(frame.rows.keys());
        self.frame = frame;
        if let Some(text) = &mut self.text {
            ui.text_edit_singleline(text);
        }
    }

    fn opens(&self, ui: &Ui, at: usize) -> bool {
        let focused = self
            .ids
            .get(&at)
            .is_some_and(|&id| ui.memory(|m| m.has_focus(id)));
        self.open == Some(at) || (focused && self.opens_on_focus == Some(at))
    }

    fn rect(&self, at: usize) -> Rect {
        *self
            .frame
            .rows
            .get(&at)
            .unwrap_or_else(|| panic!("row {at} was not drawn: {:?}", self.drawn()))
    }

    fn drawn(&self) -> Vec<usize> {
        self.frame.rows.keys().copied().collect()
    }

    fn touching(&self) -> usize {
        let view = self.frame.view;
        let rows = self.frame.rows.values();
        rows.filter(|rect| rect.bottom() > view.top() && rect.top() < view.bottom())
            .count()
    }

    fn whole_in_view(&self, at: usize) -> bool {
        self.frame.view.contains_rect(self.rect(at))
    }

    fn at(&self, y: f32) -> usize {
        let found = self
            .frame
            .rows
            .iter()
            .find(|(_, rect)| rect.top() <= y && y < rect.bottom() + SPACING);
        *found.unwrap_or_else(|| panic!("no drawn row holds {y}")).0
    }

    fn gap(&self) -> Option<String> {
        let Frame { view, rows } = &self.frame;
        let Some((mut at, mut rect)) = rows
            .iter()
            .rev()
            .find(|(_, rect)| rect.top() <= view.top() + 0.5)
            .map(|(at, rect)| (*at, *rect))
        else {
            return Some(format!("no row is drawn at the view's top: {view:?}"));
        };
        while rect.bottom() < view.bottom() && at + 1 < COUNT {
            at += 1;
            let Some(next) = rows.get(&at) else {
                return Some(format!("row {at} touches {view:?} and is not drawn"));
            };
            rect = *next;
        }
        None
    }
}

fn rows(height: fn(usize) -> f32, view: f32) -> Harness<'static, Rows> {
    rows_with(height, view, false)
}

fn rows_with(height: fn(usize) -> f32, view: f32, known: bool) -> Harness<'static, Rows> {
    let rows = Rows {
        height,
        to: None,
        reveal: None,
        open: None,
        opens_on_focus: None,
        ids: BTreeMap::new(),
        ask_focus: None,
        focused: None,
        frame: Frame::new(),
        seen: BTreeSet::new(),
        content: 0.0,
        text: None,
        known,
    };
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, |_| {})
        .with_size(egui::vec2(WIDE, view))
        .build_ui_state(|ui, rows: &mut Rows| rows.show(ui), rows);
    harness.run_steps(4);
    harness
}

fn even(_: usize) -> f32 {
    prw_ui::theme::ROW
}

fn mixed(at: usize) -> f32 {
    prw_ui::theme::ROW + float(at * 7 % 5) * 8.0
}

fn float(count: usize) -> f32 {
    f32::from(u16::try_from(count).expect("a test count fits in u16"))
}

fn tall_middle(at: usize) -> f32 {
    if (10..490).contains(&at) {
        60.0
    } else {
        20.0
    }
}

fn scroll_to(harness: &mut Harness<'static, Rows>, to: f32) {
    harness.state_mut().to = Some(to);
    harness.run_steps(4);
}

fn wheel(harness: &Harness<'static, Rows>, delta: f32) {
    harness.hover_at(egui::pos2(WIDE / 2.0, 100.0));
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta),
        modifiers: Modifiers::NONE,
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
    });
}

fn pitch(harness: &Harness<'static, Rows>) -> f32 {
    let rows = harness.state();
    rows.rect(1).top() - rows.rect(0).top()
}

#[test]
fn a_500_row_list_builds_only_the_rows_in_view_and_one_each_side() {
    let mut harness = rows(even, VIEW);
    scroll_to(&mut harness, 2000.0);
    let rows = harness.state();
    assert_eq!(rows.gap(), None);
    let drawn = rows.frame.rows.len();
    assert!(
        drawn <= rows.touching() + 2,
        "{drawn} rows built for {} in view: {:?}",
        rows.touching(),
        rows.drawn()
    );
    assert!(drawn < COUNT / 10, "{drawn} rows built of {COUNT}");
}

#[test]
fn a_row_half_in_view_is_drawn() {
    let mut harness = rows(even, VIEW);
    let pitch = pitch(&harness);
    scroll_to(&mut harness, pitch * 10.0 + 10.0);
    let rows = harness.state();
    let cut = rows.rect(10);
    let view = rows.frame.view;
    assert!(
        cut.top() < view.top() && cut.bottom() > view.top(),
        "row 10 is cut by the view's top: {cut:?} in {view:?}"
    );
    assert_eq!(rows.gap(), None);
}

#[test]
fn one_pixel_of_scroll_draws_the_edge_row() {
    let mut harness = rows(even, VIEW);
    let pitch = pitch(&harness);
    let top = harness.state().rect(0).top();
    let edge = (top + pitch * 19.0 - harness.state().frame.view.bottom()).max(0.0);
    scroll_to(&mut harness, edge);
    assert!(
        harness.state().rect(19).top() >= harness.state().frame.view.bottom() - 0.5,
        "row 19 starts at the view's bottom"
    );
    scroll_to(&mut harness, edge + 1.0);
    let rows = harness.state();
    let view = rows.frame.view;
    assert!(
        rows.rect(19).top() < view.bottom(),
        "one pixel of row 19 is in view"
    );
    rows.rect(20);
    assert_eq!(rows.gap(), None);
}

#[test]
fn a_scroll_a_fling_and_a_resize_leave_no_gap() {
    let mut harness = rows(mixed, VIEW);
    for to in 0..120 {
        harness.state_mut().to = Some(float(to));
        harness.step();
        assert_eq!(harness.state().gap(), None, "a 1 px step to {to}");
    }
    harness.state_mut().to = Some(3000.0);
    for frame in 0..3 {
        harness.step();
        assert_eq!(harness.state().gap(), None, "frame {frame} of the jump");
    }
    wheel(&harness, -1500.0);
    for frame in 0..10 {
        harness.step();
        assert_eq!(harness.state().gap(), None, "frame {frame} of the fling");
    }
    for high in [500.0, 150.0, 320.0] {
        harness.set_size(egui::vec2(WIDE, high));
        harness.step();
        assert_eq!(harness.state().gap(), None, "the resize to {high}");
    }
}

#[test]
fn rows_keep_their_measured_heights_and_an_unseen_row_gets_the_mean() {
    let mut harness = rows(mixed, VIEW);
    for to in [0.0, 60.0, 150.0] {
        scroll_to(&mut harness, to);
        harness.run_steps(2);
        let rows = harness.state();
        let measured: f32 = rows.seen.iter().map(|&at| mixed(at) + SPACING).sum();
        let mean = measured / float(rows.seen.len());
        let unseen = float(COUNT - rows.seen.len());
        let expected = measured + mean * unseen - SPACING;
        assert!(
            (rows.content - expected).abs() < 1.0,
            "at {to}: the list is {} tall, its {} measured rows and the mean for the rest give {expected}",
            rows.content,
            rows.seen.len()
        );
    }
}

#[test]
fn a_list_that_knows_its_heights_lands_a_jump_at_once_and_corrects_nothing() {
    let mut harness = rows_with(mixed, VIEW, true);
    let top_of = |row: usize| (0..row).map(|at| mixed(at) + SPACING).sum::<f32>();
    let whole = top_of(COUNT) - SPACING;
    let start = harness.state().rect(0).top();
    assert_eq!(harness.state().content, whole, "no row is guessed");

    let jump = top_of(300) + 10.0;
    harness.state_mut().to = Some(jump);
    for frame in 0..4 {
        harness.step();
        let rows = harness.state();
        assert_eq!(rows.gap(), None, "frame {frame}");
        assert_eq!(rows.drawn().first(), Some(&299), "frame {frame}");
        assert_eq!(rows.rect(300).top(), start - 10.0, "frame {frame}");
        assert_eq!(rows.content, whole, "frame {frame}");
    }
}

#[test]
fn a_corrected_estimate_keeps_the_first_visible_row_in_place() {
    let mut harness = rows(tall_middle, 300.0);
    scroll_to(&mut harness, 1_000_000.0);
    harness.run_steps(2);
    let tracked = harness.state().at(harness.state().frame.view.top() + 100.0);
    let start = harness.state().rect(tracked).top();
    let seen_before = harness.state().seen.len();
    for sent in 1..=20 {
        wheel(&harness, WHEEL);
        harness.step();
        let moved = harness.state().rect(tracked).top() - start;
        let most = WHEEL * float(sent);
        assert!(
            moved > most - WHEEL - 0.5 && moved < most + 0.5,
            "after {sent} wheel steps of {WHEEL} px, row {tracked} moved {moved} px"
        );
    }
    harness.run_steps(3);
    let moved = harness.state().rect(tracked).top() - start;
    assert!(
        (moved - WHEEL * 20.0).abs() < 0.5,
        "row {tracked} moves only by the wheel: {moved} px"
    );
    assert!(
        harness.state().seen.len() > seen_before,
        "rows taller than the mean were measured on the way"
    );
}

#[test]
fn a_fold_opened_in_a_row_keeps_the_first_visible_row_in_place() {
    let mut harness = rows(even, VIEW);
    scroll_to(&mut harness, 1000.0);
    let rows = harness.state();
    let first = rows.at(rows.frame.view.top() + 1.0);
    let start = rows.rect(first).top();
    let content = rows.content;
    harness.state_mut().open = Some(first - 1);
    harness.run_steps(4);
    let rows = harness.state();
    assert!(
        (rows.rect(first).top() - start).abs() < 0.5,
        "row {first} stays where it was"
    );
    assert!(
        (rows.content - content - FOLD).abs() < 0.5,
        "the opened row's new height is kept at once"
    );
}

#[test]
fn an_arrow_key_to_a_row_out_of_view_scrolls_it_in_and_focuses_it() {
    let mut harness = rows(even, VIEW);
    let last = harness
        .state()
        .at(harness.state().frame.view.bottom() - 1.0)
        - 1;
    harness.state_mut().ask_focus = Some(last);
    harness.run_steps(3);
    assert_eq!(harness.state().focused, Some(last));
    for step in 1..=3 {
        harness.key_press(Key::ArrowDown);
        harness.run_steps(3);
        let rows = harness.state();
        assert_eq!(rows.focused, Some(last + step), "the arrow moves the focus");
        assert!(rows.whole_in_view(last + step), "and the row is in view");
    }
}

#[test]
fn tab_to_a_row_out_of_view_scrolls_it_in_and_focuses_it() {
    let mut harness = rows(even, VIEW);
    let last = harness
        .state()
        .at(harness.state().frame.view.bottom() - 1.0)
        - 1;
    harness.state_mut().ask_focus = Some(last);
    harness.run_steps(3);
    for step in 1..=3 {
        harness.key_press(Key::Tab);
        harness.run_steps(3);
        let rows = harness.state();
        assert_eq!(rows.focused, Some(last + step), "Tab moves the focus");
        assert!(rows.whole_in_view(last + step), "and the row is in view");
    }
}

#[test]
fn a_revealed_row_out_of_view_is_drawn() {
    let mut harness = rows(mixed, VIEW);
    harness.state_mut().reveal = Some(300);
    harness.step();
    assert!(
        harness.state().drawn().contains(&300),
        "the revealed row is drawn in its own frame"
    );
    harness.run_steps(4);
    assert!(
        harness
            .state()
            .frame
            .view
            .intersects(harness.state().rect(300)),
        "and the pane's scroll brings it into view"
    );
}

#[test]
fn a_row_revealed_above_the_view_that_opens_in_that_frame_lands_where_the_pane_scrolls_it() {
    let mut harness = rows(even, VIEW);
    scroll_to(&mut harness, 3000.0);
    let rows = harness.state_mut();
    rows.reveal = Some(50);
    rows.open = Some(50);
    harness.run_steps(4);
    let rows = harness.state();
    let off = rows.rect(50).center().y - rows.frame.view.center().y;
    assert!(
        off.abs() < 0.5,
        "the pane centres row 50, and it lands {off} px from the middle"
    );
}

#[test]
fn a_row_focused_above_the_view_that_opens_in_that_frame_lands_in_view() {
    let mut harness = rows(even, VIEW);
    harness.state_mut().ask_focus = Some(5);
    harness.run_steps(3);
    scroll_to(&mut harness, 3000.0);
    harness.state_mut().opens_on_focus = Some(4);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run_steps(3);
    let rows = harness.state();
    assert_eq!(rows.focused, Some(4), "Shift-Tab moves the focus back");
    assert!(
        (rows.rect(4).height() - even(4) - FOLD).abs() < 0.5,
        "the row opens as it takes the focus"
    );
    assert!(
        rows.whole_in_view(4),
        "the opened row is whole in view: {:?} in {:?}",
        rows.rect(4),
        rows.frame.view
    );
}

#[test]
fn a_focused_row_scrolled_out_keeps_its_place_for_the_next_tab() {
    let mut harness = rows(even, VIEW);
    harness.state_mut().ask_focus = Some(5);
    harness.run_steps(3);
    scroll_to(&mut harness, 3000.0);
    let rows = harness.state();
    assert_eq!(rows.focused, Some(5), "the focus stays on its row");
    assert!(!rows.frame.view.intersects(rows.rect(5)), "out of view");
    harness.key_press(Key::Tab);
    harness.run_steps(3);
    let rows = harness.state();
    assert_eq!(
        rows.focused,
        Some(6),
        "the next Tab goes to the row after it"
    );
    assert!(rows.whole_in_view(6), "and brings it into view");
}

#[test]
fn a_text_box_below_the_list_takes_the_focus_and_the_list_stays_put() {
    let mut harness = rows(even, VIEW);
    harness.state_mut().text = Some(String::new());
    harness.run_steps(4);
    let pitch = pitch(&harness);
    let top = harness.state().rect(0).top();
    let edge = top + pitch * 20.0 + 1.0 - harness.state().frame.view.bottom();
    scroll_to(&mut harness, edge);
    let view = harness.state().frame.view;
    let cut = harness.state().rect(20);
    assert!(
        cut.top() < view.bottom() && cut.bottom() > view.bottom(),
        "row 20 is cut by the view's bottom: {cut:?} in {view:?}"
    );
    harness.get_by_role(Role::TextInput).click();
    harness.run_steps(3);
    assert!(
        harness.get_by_role(Role::TextInput).is_focused(),
        "the text box takes the focus"
    );
    let moved = harness.state().rect(20).top() - cut.top();
    assert!(
        moved.abs() < 0.5,
        "the list stays put, and row 20 moves {moved} px"
    );
}

#[test]
fn a_list_says_its_length_in_its_label() {
    let harness = rows(even, VIEW);
    harness.get_by_label("Rows, 500 rows");
}

#[test]
fn the_tally_counts_the_rows_held_and_drawn() {
    let harness = rows(even, VIEW);
    let tally = LongList::tally(&harness.ctx);
    assert_eq!(tally.rows, COUNT);
    assert_eq!(tally.drawn, harness.state().frame.rows.len());
}
