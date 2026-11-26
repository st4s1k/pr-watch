// What every board test needs: the board drawn from the saved read at 144 dpi in a window as tall as its cards, a fold
// by its chevron, a card's place, and its picture when BOARD_PICTURES names a folder.
#![allow(dead_code)] // each test file uses some of these

use eframe::egui::accesskit::Role;
use eframe::egui::{self, Color32, Pos2, Rect, Shape};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::testsjob::Outcome;
use prw_dev::{drawn, Board, Drawn, Recorder};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod keychain;
mod lanes;
mod progress;
mod reads;
mod repo;
#[allow(unused_imports)]
pub use keychain::*;
#[allow(unused_imports)] // each test file uses some
pub use lanes::*;
#[allow(unused_imports)]
pub use progress::*;
#[allow(unused_imports)] // each test file uses some
pub use reads::*;
#[allow(unused_imports)]
pub use repo::*;

pub type H = Harness<'static, Board>;

/// A stamp "2026-10-30 10:30" as a moment, this Mac's time
pub fn at(stamp: &str) -> Timestamp {
    let time: jiff::civil::DateTime = stamp.replace(' ', "T").parse().unwrap();
    time.to_zoned(TimeZone::system()).unwrap().timestamp()
}

/// A build that finished: its cost (M units), its item's size and kind, and its minutes
pub fn built(units: f64, size: &str, kind: &str, minutes: Option<f64>) -> Built {
    Built {
        units,
        size: size.into(),
        kind: kind.into(),
        minutes,
        ..Built::default()
    }
}

pub const WIDE: f32 = 1100.0;

/// Spinners ask for frames forever, so the harness runs a few steps instead of until it settles
pub fn settle(h: &mut Harness<'static, Board>) {
    h.run_steps(4);
}

pub fn board(width: f32) -> Harness<'static, Board> {
    drawn_from(Board::new(saved()), width)
}

/// The board whose buttons run their commands with the recorder, drawn from `read`
pub fn running(read: Value, rec: &Recorder, width: f32) -> Harness<'static, Board> {
    drawn_from(Board::running(read, Arc::new(rec.clone())), width)
}

pub fn drawn_from(board: Board, width: f32) -> Harness<'static, Board> {
    drawn_in(Harness::builder(), board, width)
}

/// The same, with a box for a mark no font has (a Markdown code block's copy button is drawn with one) instead of a panic
pub fn drawn_with_boxes(board: Board, width: f32) -> Harness<'static, Board> {
    drawn_in(Harness::builder().allow_missing_glyphs(), board, width)
}

fn drawn_in(builder: HarnessBuilder<Board>, board: Board, width: f32) -> Harness<'static, Board> {
    let mut h = builder
        .with_size(egui::vec2(width, 900.0))
        .with_pixels_per_point(2.0) // 144 dpi
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), board);
    settle(&mut h);
    tall(&mut h);
    h
}

/// A command runs on a thread of its own: waits (3 s at most) until the recorder has `n` calls, then draws what came back
pub fn wait_for(h: &mut Harness<'static, Board>, rec: &Recorder, n: usize) {
    let end = Instant::now() + Duration::from_secs(3);
    while rec.calls().len() < n && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(50)); // its answer reaches the board's channel
    settle(h);
}

/// Folds an open card or opens a folded one by its chevron: a title's words may show elsewhere (a "Tools" release),
/// its chevron's name only once
pub fn fold(h: &mut Harness<'static, Board>, title: &str) {
    h.get_by_label(&format!("fold {title}")).click();
    settle(h);
}

/// The saved read with nothing new for Notifications to say: the tests job passed, no error came back, nothing released,
/// no build at twice its usual cost (a Tests lane's build the test makes)
pub fn quiet() -> Value {
    let mut r = saved();
    tests_job(&mut r, |j| j.result = Some(Outcome::Passed));
    errors(&mut r, |e| e.counts.came_back = 0);
    released(&mut r, |x| x.rows.clear());
    item(&mut r, "testfix", |f| f.usual = None);
    r
}

/// The Status button's words in the header: "Status", or "Status 2" when two things want a look
pub fn status(h: &H) -> String {
    let button = h
        .query_all_by_label_contains("Status")
        .find(|n| n.accesskit_node().role() == Role::Button);
    button
        .expect("no Status button")
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// Status pressed: its popup open under it
pub fn open_status(h: &mut H) {
    let button = h
        .query_all_by_label_contains("Status")
        .find(|n| n.accesskit_node().role() == Role::Button);
    button.expect("no Status button").click();
    settle(h);
    settle(h);
}

/// Status opened and the words of its Read row: "5 read problems", "Read whole"
pub fn read_row(h: &mut H) -> String {
    open_status(h);
    let row = h
        .query_all_by_label_contains("read problem")
        .next()
        .or_else(|| h.query_all_by_label_contains("Read whole").next());
    let node = row.expect("no Read row").accesskit_node();
    node.value().or_else(|| node.label()).unwrap_or_default() // a text is a Label whose words are its value
}

/// The window as tall as its cards, so a picture holds the whole board
pub fn tall(h: &mut Harness<'static, Board>) {
    let foot = drawn(&h.ctx)
        .iter()
        .map(|d| d.frame.max.y)
        .fold(0.0, f32::max);
    let width = h.ctx.content_rect().width();
    h.set_size(egui::vec2(width, foot + 16.0));
    settle(h);
}

/// The band: the one node that says the gate holds ("Waits for room · 17:35") outside every card
pub fn band_rect(h: &Harness<'static, Board>) -> Rect {
    let cards: Vec<Rect> = drawn(&h.ctx).into_iter().map(|d| d.frame).collect();
    let free: Vec<Rect> = h
        .query_all_by_label("Waits for room · 17:35")
        .map(|n| n.rect())
        .filter(|r| !cards.iter().any(|c| c.contains(r.center())))
        .collect();
    assert_eq!(
        free.len(),
        1,
        "the band is not the one such line outside the cards: {free:?}"
    );
    free[0]
}

pub fn card(h: &Harness<'static, Board>, key: &str) -> Drawn {
    drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == key)
        .unwrap_or_else(|| panic!("no {key} card"))
}

/// Saves the picture, cut to `around` (the whole window when none), when BOARD_PICTURES names a folder. The window is
/// first cut to what the picture needs, as a texture holds 8192 pixels a side at most (the whole board open is
/// taller), then set back
pub fn picture(h: &mut Harness<'static, Board>, name: &str, around: Option<Rect>) {
    let Ok(folder) = std::env::var("BOARD_PICTURES") else {
        return;
    };
    let ppp = 2.0;
    let was = h.ctx.content_rect().size();
    let high = around
        .map_or(was.y, |r| r.max.y + 24.0)
        .min(8192.0 / ppp - 8.0);
    h.set_size(egui::vec2(was.x, high));
    settle(h);
    let img = h.render().expect("render");
    h.set_size(was);
    settle(h);
    let r = around
        .map(|r| r.expand(24.0))
        .unwrap_or(h.ctx.content_rect());
    let (x, y) = (
        (r.min.x.max(0.0) * ppp) as u32,
        (r.min.y.max(0.0) * ppp) as u32,
    );
    let w = ((r.width() * ppp) as u32).min(img.width() - x);
    let high = ((r.height() * ppp) as u32).min(img.height() - y);
    let cut = image::imageops::crop_imm(&img, x, y, w, high).to_image();
    cut.save(format!("{folder}/{name}.png")).expect("save");
}

/// The `nth` button called `name` (the board's order, top to bottom); a card's own
pub fn click(h: &mut H, name: &str, nth: usize) {
    h.query_all(By::new().label(name).role(Role::Button))
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}th {name} button"))
        .click();
    settle(h);
}

/// The button called `name` inside the card `key`
pub fn click_in(h: &mut H, key: &str, name: &str) {
    let frame = card(h, key).frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("no {name} button in {key}"))
        .click();
    settle(h);
}

/// A dropdown's option: its words, not the face's label or the switch's
pub fn choose(h: &mut H, dropdown: &str, option: &str) {
    h.get_by_label(dropdown).click();
    settle(h);
    h.query_all(By::new().label(option))
        .find(|n| n.accesskit_node().role() != Role::Label)
        .unwrap_or_else(|| panic!("no {option} in {dropdown}"))
        .click();
    settle(h);
}

/// Hovers the row with `words` in it, so its actions show
pub fn hover(h: &mut H, words: &str) {
    let at = h.get_by_label_contains(words).rect();
    h.hover_at(at.center());
    settle(h);
    settle(h);
}

/// Right-clicks the row (or card line) with `words` in it, so its menu opens
pub fn right_click(h: &mut H, words: &str) {
    h.get_by_label_contains(words).click_secondary();
    settle(h);
    settle(h);
}

pub fn title(list: &Value) -> String {
    list.as_str().unwrap().to_string()
}

pub fn first(h: &Value) -> String {
    title(&h["title"]).chars().take(30).collect()
}

/// A tools folder with the watched folders and a script at the program's place (a press starts that): it prints
/// {"n": <the run's number>}, or fails while a file called fail is there
pub struct World(PathBuf);

impl World {
    pub fn new(name: &str) -> World {
        let dir = std::env::temp_dir().join(format!("board-window-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["state", "queue", "sessions"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let program = dir.join("board-window/target/release/prw-dev");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(
            &program,
            "#!/bin/bash\ndir=$PR_WATCH_TOOLS\n\
             if [ -e \"$dir/fail\" ]; then echo 'read broke' >&2; exit 1; fi\n\
             n=$(( $(cat \"$dir/count\" 2>/dev/null || echo 0) + 1 ))\n\
             echo $n > \"$dir/count\"\necho \"{\\\"n\\\": $n}\"\n",
        )
        .unwrap();
        fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        World(dir)
    }

    pub fn touch(&self, name: &str) {
        fs::write(
            self.0.join("state").join(name),
            Instant::now().elapsed().as_nanos().to_string(),
        )
        .unwrap();
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What the last frame painted: each rectangle (its place, whether it is filled, the width of its outline) and each
/// straight line (its two ends, its width)
pub type Painted = (Vec<(Rect, bool, f32)>, Vec<([Pos2; 2], f32)>);

pub fn painted(h: &Harness<'static, Board>) -> Painted {
    fn walk(shape: &Shape, out: &mut Painted) {
        match shape {
            Shape::Rect(r) => out.0.push((r.rect, r.fill.a() > 0, r.stroke.width)),
            Shape::LineSegment { points, stroke } => out.1.push((*points, stroke.width)),
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = (vec![], vec![]);
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// One painted text: its words, its first colour and its place
pub struct Text {
    pub words: String,
    pub colour: Color32,
    pub rect: Rect,
}

/// Each text the last frame painted, and each filled circle (its centre, its radius, its fill)
pub fn texts_and_dots(h: &Harness<'static, Board>) -> (Vec<Text>, Vec<(Pos2, f32, Color32)>) {
    fn walk(shape: &Shape, out: &mut (Vec<Text>, Vec<(Pos2, f32, Color32)>)) {
        match shape {
            Shape::Text(t) => out.0.push(Text {
                words: t.galley.text().to_string(),
                colour: t
                    .galley
                    .job
                    .sections
                    .first()
                    .map_or(Color32::PLACEHOLDER, |s| s.format.color),
                rect: t.galley.rect.translate(t.pos.to_vec2()),
            }),
            Shape::Circle(c) => out.1.push((c.center, c.radius, c.fill)),
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = (vec![], vec![]);
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// A tools folder (`<dir>/dev`) in the target's tmp folder with real queue, items and state files; its parent is a
/// git repo with no commit, so the read's git calls fail at once and never reach a real repo
pub struct Tools(PathBuf);

impl Tools {
    pub fn new(name: &str) -> Tools {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("tools-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev")).unwrap();
        let init = std::process::Command::new("git")
            .args(["init", "-q", "-b", "main"])
            .arg(&dir)
            .status()
            .unwrap();
        assert!(init.success());
        Tools(dir.join("dev"))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A file under the tools folder, its folders made
    pub fn file(&self, rel: &str, text: &str) {
        let at = self.0.join(rel);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }

    /// An item pair: queue/`sub`/`id`.json (the fields of `extra` over the usual ones) and queue/items/`id`.md
    pub fn item(&self, sub: &str, id: &str, extra: Value) {
        let lane = sub.rsplit('/').next().unwrap();
        let mut item = serde_json::json!({"id": id, "title": format!("Title of {id}."), "size": "S", "kind": "feature",
            "lane": lane, "content": [format!("items/{id}.md")], "queued": "2026-10-20 10:00"});
        for (key, value) in extra.as_object().unwrap() {
            item[key] = value.clone();
        }
        self.file(&format!("queue/{sub}/{id}.json"), &item.to_string());
        self.file(
            &format!("queue/items/{id}.md"),
            &format!("Why: {id} text.\n"),
        );
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}
