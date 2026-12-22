use crate::common;

use common::fixed::STAGES_TICKETS_WORLD;
use common::{fresh, label_shown, ticket_row};
use eframe::egui::{self, vec2};
use egui_kittest::{kittest::Queryable, Harness};
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::expand::{Comment, Comments};
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::tickets::{Tickets, TicketsRead};
use serde_json::{json, Value};
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

const STORY: &str = "API-212";
const SUBTASK: &str = "API-213";
const CLOSE: &str = "Close the picture";

type File = Result<Vec<u8>, String>;

#[derive(Clone, Default)]
struct Reads {
    asked: Arc<Mutex<Vec<String>>>,
    held: Arc<Mutex<Vec<Sender<File>>>>,
}

impl Reads {
    fn all(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn of(&self, kind: &str) -> Vec<String> {
        self.all()
            .into_iter()
            .filter(|one| one.starts_with(kind))
            .collect()
    }
}

struct Pictured {
    tickets: Tickets,
    comments: Vec<Comment>,
    list: Result<Vec<TicketPicture>, String>,
    file: File,
    holds: Option<PictureSize>,
    reads: Reads,
}

impl Pictured {
    fn with(comments: Vec<Comment>, names: &[&str]) -> Self {
        Self {
            tickets: Tickets::parse(STAGES_TICKETS_WORLD).expect("a valid tickets world"),
            comments,
            list: Ok(names
                .iter()
                .enumerate()
                .map(|(at, name)| TicketPicture {
                    id: format!("{}", at + 1),
                    name: (*name).to_string(),
                })
                .collect()),
            file: Ok(png(80, 40)),
            holds: None,
            reads: Reads::default(),
        }
    }

    fn window(self, name: &str, key: &str) -> (Harness<'static, App>, Reads) {
        let reads = self.reads.clone();
        let layout = fresh(&format!("ticketpictures-{name}.json"));
        let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
            .with_size(vec2(1400.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(move |_cc| App::new(layout, Box::new(self)));
        harness.run_steps(3);
        harness.state_mut().focus_pane(Pane::Tickets);
        harness.state_mut().focus_pane(Pane::Detail);
        harness.run_steps(6);
        harness.state_mut().state.tickets.picked = Some(key.into());
        harness.run_steps(6);
        (harness, reads)
    }
}

fn sent<T>(answer: T) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    let _ = send.send(answer);
    receive
}

impl Prw for Pictured {
    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        sent(Ok(MyPrs {
            jira_signed_in: true,
            ..MyPrs::default()
        }))
    }

    fn tickets(&self, _read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        sent(Ok(self.tickets.clone()))
    }

    fn comments(&self, _key: String) -> Receiver<Result<Comments, String>> {
        sent(Ok(Comments {
            ok: Some(true),
            message: String::new(),
            rows: self.comments.clone(),
        }))
    }

    fn ticket_pictures(&self, key: String) -> Receiver<Result<Vec<TicketPicture>, String>> {
        self.reads.asked.lock().unwrap().push(format!("list {key}"));
        sent(self.list.clone())
    }

    fn ticket_picture(&self, id: String, size: PictureSize) -> Receiver<File> {
        let kind = match size {
            PictureSize::Thumb => "small",
            PictureSize::Full => "full",
        };
        self.reads
            .asked
            .lock()
            .unwrap()
            .push(format!("{kind} {id}"));
        if self.holds == Some(size) {
            let (send, receive) = mpsc::channel();
            self.reads.held.lock().unwrap().push(send);
            return receive;
        }
        sent(self.file.clone())
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(width, height, image::Rgba([200, 40, 40, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

fn words(text: &str) -> Value {
    json!({"type": "paragraph", "content": [{"type": "text", "text": text}]})
}

fn media(name: &str) -> Value {
    json!({"type": "mediaSingle", "content": [{"type": "media", "attrs": {
        "type": "file", "id": "6f1c", "alt": name, "collection": "", "width": 800, "height": 400
    }}]})
}

fn unnamed() -> Value {
    json!({"type": "mediaSingle", "content": [{"type": "media", "attrs": {"type": "file", "id": "6f1c"}}]})
}

fn doc(content: &[Value]) -> Value {
    json!({"type": "doc", "version": 1, "content": content})
}

fn comment(key: &str, id: &str, content: &[Value]) -> Comment {
    Comment {
        key: key.into(),
        id: id.into(),
        who: "Lena Park".into(),
        full: "2026-12-01T09:14:00.000+0000".into(),
        body: doc(content),
        ..Comment::default()
    }
}

fn one_picture() -> Vec<Comment> {
    vec![comment(
        STORY,
        "1",
        &[
            words("The first words"),
            media("image-1.png"),
            words("The last words"),
        ],
    )]
}

fn open_fold(harness: &mut Harness<'static, App>, fold: &str) {
    harness
        .get_by_role_and_label(egui::Role::Button, fold)
        .click();
    harness.run_steps(4);
}

fn settle(harness: &mut Harness<'static, App>, done: impl Fn(&Harness<'static, App>) -> bool) {
    for _ in 0..500 {
        if done(harness) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
        harness.run_steps(1);
    }
    panic!("the window never got there");
}

fn wait_for(harness: &mut Harness<'static, App>, label: &str) {
    settle(harness, |harness| label_shown(harness, label));
}

fn wheel(harness: &mut Harness<'static, App>, delta: f32) {
    let at = harness
        .state()
        .pane_rect(Pane::Detail)
        .expect("Detail is drawn")
        .center();
    harness.hover_at(at);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, delta),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(3);
}

fn held_bytes(ctx: &egui::Context) -> usize {
    let loaders = ctx.loaders();
    let images: usize = loaders.image.lock().iter().map(|one| one.byte_size()).sum();
    let textures: usize = loaders
        .texture
        .lock()
        .iter()
        .map(|one| one.byte_size())
        .sum();
    images + textures
}

#[test]
fn a_picture_in_a_comment_shows_small_and_a_click_shows_it_large_until_esc() {
    let (mut harness, reads) =
        Pictured::with(one_picture(), &["image-1.png"]).window("click", STORY);
    open_fold(&mut harness, "Comments");
    wait_for(&mut harness, "Open image-1.png");
    assert!(label_shown(&harness, "File: image-1.png"));
    assert_eq!(reads.all(), ["list API-212", "small 1"]);

    harness.get_by_label("Open image-1.png").click();
    let mut frames = 0;
    while !label_shown(&harness, CLOSE) {
        harness.step();
        frames += 1;
        assert!(frames <= 2, "one frame for the press, one for the release");
    }
    harness.run_steps(6);
    assert_eq!(reads.of("full"), ["full 1"]);
    assert_eq!(reads.all().len(), 3);

    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(!label_shown(&harness, CLOSE));
    assert!(label_shown(&harness, "The first words"));
    assert!(label_shown(&harness, "Open image-1.png"));
}

#[test]
fn a_picture_in_the_description_shows_small_between_its_words() {
    let mut prw = Pictured::with(Vec::new(), &["image-1.png"]);
    ticket_row(&mut prw.tickets, STORY)
        .and_then(|row| row.side.as_mut())
        .expect("the story has a side")
        .doc = doc(&[
        words("The first words"),
        media("image-1.png"),
        words("The last words"),
    ]);
    let (mut harness, _) = prw.window("description", STORY);
    open_fold(&mut harness, "Description");
    wait_for(&mut harness, "Open image-1.png");
    let y = |label: &str| harness.get_by_label(label).rect().center().y;
    let shown = [
        y("The first words"),
        y("Open image-1.png"),
        y("File: image-1.png"),
        y("The last words"),
    ];
    assert!(shown.is_sorted(), "{shown:?}");
}

#[test]
fn a_closed_fold_reads_no_picture() {
    let (mut harness, reads) =
        Pictured::with(one_picture(), &["image-1.png"]).window("closed", STORY);
    harness.run_steps(20);
    assert!(reads.all().is_empty(), "{:?}", reads.all());
}

#[test]
fn a_picture_far_below_is_read_only_when_it_is_scrolled_to() {
    let names: Vec<String> = (1..=12).map(|at| format!("image-{at}.png")).collect();
    let mut content: Vec<Value> = (0..80).map(|at| words(&format!("Line {at}"))).collect();
    content.extend(names.iter().map(|name| media(name)));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (mut harness, reads) =
        Pictured::with(vec![comment(STORY, "1", &content)], &names).window("far", STORY);
    open_fold(&mut harness, "Comments");
    harness.run_steps(20);
    assert!(reads.of("small").is_empty(), "{:?}", reads.all());

    for _ in 0..200 {
        if !reads.of("small").is_empty() {
            break;
        }
        wheel(&mut harness, -60.0);
    }
    let first = reads.of("small").len();
    assert!((1..12).contains(&first), "{first} small copies at first");
    for _ in 0..200 {
        wheel(&mut harness, -60.0);
    }
    let mut all = reads.of("small");
    assert_eq!(all.len(), 12, "each is read once: {all:?}");
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 12);
}

#[test]
fn at_most_four_pictures_are_read_at_once() {
    let names = ["a.png", "b.png", "c.png", "d.png", "e.png", "f.png"];
    let content: Vec<Value> = names
        .iter()
        .map(|name| {
            json!({"type": "mediaSingle", "content": [
                {"type": "media", "attrs": {"type": "file", "alt": name}}
            ]})
        })
        .collect();
    let mut prw = Pictured::with(vec![comment(STORY, "1", &content)], &names);
    prw.holds = Some(PictureSize::Thumb);
    let (mut harness, reads) = prw.window("four", STORY);
    open_fold(&mut harness, "Comments");
    harness.run_steps(10);
    assert_eq!(reads.of("small").len(), 4);
    let first = reads.held.lock().unwrap().remove(0);
    first.send(Ok(png(8, 4))).unwrap();
    harness.run_steps(6);
    assert_eq!(reads.of("small").len(), 5);
}

#[test]
fn a_picture_that_cannot_show_leaves_its_file_line_and_is_asked_once() {
    let content = [
        media("gone.png"),
        media("moves.gif"),
        media("image-1.png"),
        unnamed(),
    ];
    let mut prw = Pictured::with(
        vec![comment(STORY, "1", &content)],
        &["image-1.png", "moves.gif"],
    );
    prw.file = Err("Can't read Jira pictures: 404".into());
    let (mut harness, reads) = prw.window("lines", STORY);
    open_fold(&mut harness, "Comments");
    harness.run_steps(20);
    for line in [
        "File: gone.png",
        "File: moves.gif",
        "File: image-1.png",
        "File: no name, see it in Jira",
    ] {
        assert!(label_shown(&harness, line), "{line}");
    }
    for name in ["gone.png", "moves.gif", "image-1.png"] {
        assert!(!label_shown(&harness, &format!("Open {name}")), "{name}");
    }
    assert_eq!(reads.all(), ["list API-212", "small 1"]);
    harness.get_by_label("File: image-1.png").hover();
    harness.run_steps(60);
    assert!(label_shown(&harness, "Can't read Jira pictures: 404"));
}

#[test]
fn a_failed_list_and_bytes_that_are_no_picture_leave_the_file_line() {
    let mut refused = Pictured::with(one_picture(), &[]);
    refused.list = Err("Can't read Jira pictures: no Jira login".into());
    let mut broken = Pictured::with(one_picture(), &["image-1.png"]);
    broken.file = Ok(b"not a picture".to_vec());
    for (name, prw) in [("refused", refused), ("broken", broken)] {
        let (mut harness, _) = prw.window(name, STORY);
        open_fold(&mut harness, "Comments");
        harness.run_steps(20);
        assert!(label_shown(&harness, "File: image-1.png"), "{name}");
        assert!(!label_shown(&harness, "Open image-1.png"), "{name}");
        assert!(label_shown(&harness, "The last words"), "{name}");
    }
}

#[test]
fn each_opened_ticket_asks_for_its_own_pictures() {
    let rows = vec![
        comment(STORY, "1", &[media("image-1.png")]),
        comment(SUBTASK, "2", &[media("image-1.png")]),
    ];
    for key in [STORY, SUBTASK] {
        let (mut harness, reads) =
            Pictured::with(rows.clone(), &["image-1.png"]).window(&format!("key-{key}"), key);
        open_fold(&mut harness, "Comments");
        wait_for(&mut harness, "Open image-1.png");
        assert_eq!(reads.of("list"), [format!("list {key}")]);
    }
}

#[test]
fn the_text_under_a_picture_does_not_move_when_the_picture_comes() {
    let mut prw = Pictured::with(one_picture(), &["image-1.png"]);
    prw.holds = Some(PictureSize::Thumb);
    let (mut harness, reads) = prw.window("place", STORY);
    open_fold(&mut harness, "Comments");
    harness.run_steps(6);
    assert!(!label_shown(&harness, "Open image-1.png"));
    let before = harness.get_by_label("The last words").rect();
    let small = reads.held.lock().unwrap().remove(0);
    small.send(Ok(png(480, 240))).unwrap();
    wait_for(&mut harness, "Open image-1.png");
    assert_eq!(harness.get_by_label("The last words").rect(), before);
    let shown = harness.get_by_label("Open image-1.png").rect();
    assert_eq!(shown.size(), vec2(240.0, theme::THUMB_SENT));
}

#[test]
fn the_full_picture_takes_the_small_ones_place_and_is_forgotten_at_close() {
    let mut prw = Pictured::with(one_picture(), &["image-1.png"]);
    prw.holds = Some(PictureSize::Full);
    let (mut harness, reads) = prw.window("full", STORY);
    open_fold(&mut harness, "Comments");
    wait_for(&mut harness, "Open image-1.png");
    let small_only = held_bytes(&harness.ctx);
    harness.get_by_label("Open image-1.png").click();
    harness.run_steps(6);
    assert_eq!(
        harness
            .get_by_role_and_label(egui::Role::Image, "image-1.png")
            .rect()
            .size(),
        vec2(80.0, 40.0)
    );
    let full = reads.held.lock().unwrap().remove(0);
    full.send(Ok(png(400, 200))).unwrap();
    settle(&mut harness, |harness| {
        harness
            .query_all_by_role_and_label(egui::Role::Image, "image-1.png")
            .any(|node| node.rect().size() == vec2(400.0, 200.0))
    });
    assert!(held_bytes(&harness.ctx) > small_only);
    harness.get_by_label(CLOSE).click();
    harness.run_steps(4);
    assert!(!label_shown(&harness, CLOSE));
    assert_eq!(held_bytes(&harness.ctx), small_only);
}

fn full_fails(name: &str, full: File, why: &str) {
    let mut prw = Pictured::with(one_picture(), &["image-1.png"]);
    prw.holds = Some(PictureSize::Full);
    let (mut harness, reads) = prw.window(name, STORY);
    open_fold(&mut harness, "Comments");
    wait_for(&mut harness, "Open image-1.png");
    let small_only = held_bytes(&harness.ctx);
    harness.get_by_label("Open image-1.png").click();
    harness.run_steps(6);
    reads.held.lock().unwrap().remove(0).send(full).unwrap();
    let line = format!("Small copy only. {why}");
    wait_for(&mut harness, &line);
    let shown = harness.get_by_role_and_label(egui::Role::Image, "image-1.png");
    assert_eq!(shown.rect().size(), vec2(80.0, 40.0));
    assert!(harness.get_by_label(&line).rect().top() >= shown.rect().bottom());
    assert_eq!(held_bytes(&harness.ctx), small_only);

    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    harness.get_by_label("Open image-1.png").click();
    harness.run_steps(6);
    assert!(label_shown(&harness, &line), "the reason is kept");
    assert_eq!(reads.of("full"), ["full 1"], "and Jira is not asked again");
}

#[test]
fn a_full_picture_with_too_long_a_side_leaves_the_small_copy_and_says_so() {
    let side = u32::try_from(egui::Context::default().input(|i| i.max_texture_side)).unwrap() + 1;
    full_fails(
        "too-large",
        Ok(png(1, side)),
        &format!("The picture is too large to show here: 1 x {side} pixels."),
    );
}

#[test]
fn a_full_picture_jira_did_not_give_leaves_the_small_copy_and_says_why() {
    let why = "Can't read Jira pictures: 403";
    full_fails("no-full", Err(why.into()), why);
}

#[test]
fn a_full_picture_that_does_not_decode_leaves_the_small_copy_and_says_so() {
    let mut cut = png(400, 200);
    cut.truncate(60);
    for (name, bytes) in [("no-header", b"not a picture".to_vec()), ("cut", cut)] {
        full_fails(name, Ok(bytes), "This picture can't be shown.");
    }
}

#[test]
fn closing_expand_ticket_leaves_the_pictures_detail_holds() {
    let (mut harness, _) = Pictured::with(one_picture(), &["image-1.png"]).window("both", STORY);
    open_fold(&mut harness, "Comments");
    wait_for(&mut harness, "Open image-1.png");
    let detail_only = held_bytes(&harness.ctx);
    harness.get_by_label("Expand ticket").click();
    settle(&mut harness, |harness| {
        harness.query_all_by_label("Open image-1.png").count() == 2
    });
    harness.get_by_label("Close the ticket").click();
    let mut least = usize::MAX;
    while label_shown(&harness, "Close the ticket") {
        harness.step();
        least = least.min(held_bytes(&harness.ctx));
    }
    assert!(least >= detail_only, "{least} held, {detail_only} before");
}

#[test]
fn another_ticket_forgets_the_small_pictures_of_the_last_one() {
    let (mut harness, _) = Pictured::with(one_picture(), &["image-1.png"]).window("forget", STORY);
    let before = held_bytes(&harness.ctx);
    open_fold(&mut harness, "Comments");
    wait_for(&mut harness, "Open image-1.png");
    assert!(held_bytes(&harness.ctx) > before);
    harness.state_mut().state.tickets.picked = Some(SUBTASK.into());
    harness.run_steps(4);
    assert_eq!(held_bytes(&harness.ctx), before);
}

#[test]
fn in_the_tickets_own_dialog_esc_closes_the_picture_first_and_the_ticket_second() {
    let (mut harness, reads) =
        Pictured::with(one_picture(), &["image-1.png"]).window("dialog", STORY);
    harness.get_by_label("Expand ticket").click();
    harness.run_steps(4);
    wait_for(&mut harness, "Open image-1.png");
    let before = reads.of("full").len();
    harness.get_by_label("Open image-1.png").click();
    harness.run_steps(6);
    assert!(label_shown(&harness, CLOSE));
    assert_eq!((before, reads.of("full").len()), (0, 1));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(!label_shown(&harness, CLOSE));
    assert!(label_shown(&harness, "Close the ticket"));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(!label_shown(&harness, "Close the ticket"));
}

#[test]
fn a_small_copy_is_asked_at_twice_the_height_it_is_drawn_at() {
    let height = u16::try_from(PictureSize::THUMB_HEIGHT).map(f32::from);
    assert_eq!(height, Ok(2.0 * theme::THUMB_SENT));
}
