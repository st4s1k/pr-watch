use eframe::egui::accesskit::Role;
use eframe::egui::{self, Color32, Pos2, Rect, Shape};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use image::RgbaImage;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::testsjob::Outcome;
use prw_dev::{drawn, Board, Drawn, Recorder};
use prw_ui::theme::CONTROL_HIGH;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod checkcase;
mod cutout;
mod httprequest;
mod httpserver;
mod keychain;
mod lanes;
mod progress;
mod reads;
mod repo;
mod traced;
#[allow(unused_imports)]
pub use checkcase::*;
#[allow(unused_imports)]
pub use cutout::*;
#[allow(unused_imports)]
pub use httprequest::*;
#[allow(unused_imports)]
pub use httpserver::*;
#[allow(unused_imports)]
pub use keychain::*;
#[allow(unused_imports)]
pub use lanes::*;
#[allow(unused_imports)]
pub use progress::*;
#[allow(unused_imports)]
pub use reads::*;
#[allow(unused_imports)]
pub use repo::*;
#[allow(unused_imports)]
pub use traced::*;

pub type H = Harness<'static, Board>;

pub fn at(stamp: &str) -> Timestamp {
    let time: jiff::civil::DateTime = stamp.replace(' ', "T").parse().unwrap();
    time.to_zoned(TimeZone::system()).unwrap().timestamp()
}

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
const LARGEST_PICTURE: f32 = 8192.0;

pub fn settle(h: &mut Harness<'static, Board>) {
    h.run_steps(4);
}

pub fn board(width: f32) -> Harness<'static, Board> {
    drawn_from(Board::new(saved()), width)
}

pub fn running(read: Value, rec: &Recorder, width: f32) -> Harness<'static, Board> {
    drawn_from(Board::running(read, Arc::new(rec.clone())), width)
}

pub fn drawn_from(board: Board, width: f32) -> Harness<'static, Board> {
    drawn_in(Harness::builder(), board, width)
}

pub fn drawn_with_boxes(board: Board, width: f32) -> Harness<'static, Board> {
    drawn_in(Harness::builder().allow_missing_glyphs(), board, width)
}

fn fixed_load() -> prw_ui::loadreading::Reading {
    let none = prw_ui::loadreading::Texts {
        ps: String::new(),
        vm_stat: String::new(),
        sysctl: String::new(),
        df_main: String::new(),
        df_builds: None,
    };
    prw_ui::loadreading::Reading::parse([2.0; 3], 8, 16.0, &none, |_| false)
}

pub fn card_set_up(ctx: &egui::Context) {
    prw_dev::fonts::Fonts::install(ctx);
    egui_extras::install_image_loaders(ctx);
}

pub fn card_alone(
    card: prw_dev::panes::DevCard,
    width: f32,
    height: f32,
    board: Board,
) -> Harness<'static, Board> {
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, |ctx| {
        card_set_up(ctx);
        prw_ui::collision::watch(ctx);
    })
    .with_size(egui::vec2(width, height))
    .with_pixels_per_point(2.0)
    .allow_missing_glyphs()
    .build_ui_state(move |ui, b: &mut Board| card.draw(ui, b), board);
    h.run_steps(4);
    h
}

fn drawn_in(builder: HarnessBuilder<Board>, board: Board, width: f32) -> Harness<'static, Board> {
    let mut h = builder
        .with_size(egui::vec2(width, 900.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            |ui, b: &mut Board| {
                prw_ui::loadmeter::fix(ui.ctx(), fixed_load);
                b.ui(ui);
            },
            board,
        );
    h.run_steps(1);
    tall(&mut h);
    h
}

pub fn wait_for(h: &mut Harness<'static, Board>, rec: &Recorder, n: usize) {
    settle(h);
    let end = Instant::now() + Duration::from_secs(3);
    while rec.calls().len() < n && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let calls = rec.calls();
    assert!(
        calls.len() >= n,
        "expected at least {n} calls, saw {calls:?}"
    );
    std::thread::sleep(Duration::from_millis(50));
    settle(h);
}

pub fn fold(h: &mut Harness<'static, Board>, title: &str) {
    h.get_by_label(&format!("fold {title}")).click();
    settle(h);
}

pub fn quiet() -> Value {
    let mut r = saved();
    tests_job(&mut r, |j| j.result = Some(Outcome::Passed));
    errors(&mut r, |e| e.counts.came_back = 0);
    released(&mut r, |x| x.rows.clear());
    r
}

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

pub fn open_status(h: &mut H) {
    let button = h
        .query_all_by_label_contains("Status")
        .find(|n| n.accesskit_node().role() == Role::Button);
    button.expect("no Status button").click();
    settle(h);
    settle(h);
}

pub fn read_row(h: &mut H) -> String {
    open_status(h);
    let row = h
        .query_all_by_label_contains("read problem")
        .next()
        .or_else(|| h.query_all_by_label_contains("Read whole").next());
    let node = row.expect("no Read row").accesskit_node();
    node.value().or_else(|| node.label()).unwrap_or_default()
}

pub fn tall(h: &mut Harness<'static, Board>) {
    let foot = drawn(&h.ctx)
        .iter()
        .map(|d| d.frame.max.y)
        .fold(0.0, f32::max);
    let width = h.ctx.content_rect().width();
    h.set_size(egui::vec2(width, foot + 16.0));
    h.run_steps(2);
}

pub fn card(h: &Harness<'static, Board>, key: &str) -> Drawn {
    drawn(&h.ctx)
        .into_iter()
        .find(|d| d.key == key)
        .unwrap_or_else(|| panic!("no {key} card"))
}

pub fn picture(harness: &mut Harness<'static, Board>, name: &str, around: Option<Rect>) {
    let Ok(folder) = std::env::var("BOARD_PICTURES") else {
        return;
    };
    let cut = part_drawn(harness, around)
        .or_else(|| {
            let was = harness.ctx.pixels_per_point();
            draw_at(harness, 1.0);
            let cut = part_drawn(harness, around);
            draw_at(harness, was);
            cut
        })
        .unwrap_or_else(|| panic!("{name} lies outside the largest picture"));
    cut.save(format!("{folder}/{name}.png")).expect("save");
}

fn part_drawn(h: &mut H, around: Option<Rect>) -> Option<RgbaImage> {
    let ppp = h.ctx.pixels_per_point();
    let was = h.ctx.content_rect().size();
    let high = around
        .map_or(was.y, |r| r.max.y + 24.0)
        .min(LARGEST_PICTURE / ppp - 8.0);
    h.set_size(egui::vec2(was.x, high));
    settle(h);
    let img = h.render().expect("render");
    h.set_size(was);
    settle(h);
    let part = around.unwrap_or(h.ctx.content_rect());
    let margin = if around.is_some() { 24.0 } else { 0.0 };
    Cutout::of(part, ppp, &img)?;
    Cutout::image(part.expand(margin), ppp, &img)
}

fn draw_at(h: &mut H, ppp: f32) {
    let size = h.ctx.content_rect().size();
    h.set_pixels_per_point(ppp);
    h.run_steps(1);
    h.set_size(size);
    h.run_steps(1);
}

pub fn pixels(length: f32) -> u32 {
    length.max(0.0).to_u32().unwrap_or_default()
}

pub fn click(h: &mut H, name: &str, nth: usize) {
    h.query_all(By::new().label(name).role(Role::Button))
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}th {name} button"))
        .click();
    settle(h);
}

pub fn click_in(h: &mut H, key: &str, name: &str) {
    let frame = card(h, key).frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("no {name} button in {key}"))
        .click();
    settle(h);
}

pub fn row(h: &H, key: &str, words: &str) -> Rect {
    let frame = card(h, key).frame;
    let found = h
        .query_all_by_label(words)
        .map(|n| n.rect().center())
        .find(|at| frame.contains(*at))
        .unwrap_or_else(|| panic!("no {words} row in {key}"));
    Rect::from_x_y_ranges(
        frame.x_range(),
        (found.y - CONTROL_HIGH / 2.0)..=(found.y + CONTROL_HIGH / 2.0),
    )
}

pub fn choose(h: &mut H, dropdown: &str, option: &str) {
    h.get_by_label(dropdown).click();
    settle(h);
    h.query_all(By::new().label(option))
        .find(|n| !matches!(n.accesskit_node().role(), Role::Label | Role::Switch))
        .unwrap_or_else(|| panic!("no {option} in {dropdown}"))
        .click();
    settle(h);
}

pub fn hover(h: &mut H, words: &str) {
    let at = h.get_by_label_contains(words).rect();
    h.hover_at(at.center());
    settle(h);
    settle(h);
}

pub fn right_click(h: &mut H, words: &str) {
    h.get_by_label_contains(words).click_secondary();
    settle(h);
    settle(h);
}

fn priorities(h: &H) -> Vec<Rect> {
    h.query_all(By::new().label_contains("Priority").role(Role::Button))
        .map(|n| n.rect())
        .collect()
}

pub fn open_priority(h: &mut H, words: &str) {
    let heads = priorities(h);
    right_click(h, words);
    h.query_all(By::new().label_contains("Priority").role(Role::Button))
        .find(|n| !heads.contains(&n.rect()))
        .expect("Priority in the menu")
        .click();
    settle(h);
    settle(h);
}

pub fn title(list: &Value) -> String {
    list.as_str().unwrap().to_string()
}

pub fn first(h: &Value) -> String {
    title(&h["title"]).chars().take(30).collect()
}

pub fn error_label(row: &prw_dev::reader::errors::ErrorRow) -> String {
    row.message.strip_prefix(&row.id).map_or_else(
        || row.message.clone(),
        |w| format!("{} {}", w.trim(), row.id),
    )
}

static FRESH: AtomicUsize = AtomicUsize::new(0);

pub fn fresh(root: &Path, kind: &str, name: &str) -> PathBuf {
    let dir = root.join(format!(
        "{kind}-{name}-{}-{}",
        std::process::id(),
        FRESH.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

pub fn second_name(file: &Path) -> PathBuf {
    let old = file.with_file_name("second-name");
    fs::hard_link(file, &old).unwrap();
    old
}

pub struct World(PathBuf);

impl World {
    pub fn new(name: &str) -> World {
        let dir = fresh(&std::env::temp_dir(), "board-window", name);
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

pub struct Text {
    pub words: String,
    pub colour: Color32,
    pub rect: Rect,
}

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

pub struct Tools(PathBuf);

impl Tools {
    pub fn new(name: &str) -> Tools {
        let dir = fresh(Path::new(env!("CARGO_TARGET_TMPDIR")), "tools", name);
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

    pub fn file(&self, rel: &str, text: &str) {
        let at = self.0.join(rel);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, text).unwrap();
    }

    pub fn priority(&self, sub: &str, id: &str, level: &str) {
        let at = self.0.join(format!("queue/{sub}/{id}.json"));
        let mut item: Value = serde_json::from_str(&fs::read_to_string(&at).unwrap()).unwrap();
        item["priority"] = level.into();
        fs::write(at, item.to_string()).unwrap();
    }

    pub fn item(&self, sub: &str, id: &str, extra: Value) {
        let lane = sub.rsplit('/').next().unwrap();
        let mut item = serde_json::json!({"id": id, "title": format!("Title of {id}."), "size": "S", "kind": "feature",
            "lane": lane, "queued": "2026-10-20 10:00"});
        let Value::Object(map) = extra else {
            panic!("extra is not an object");
        };
        for (key, value) in map {
            item[key] = value;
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

pub fn by<'a>(head: &'a prw_dev::cards::Head, what: &str) -> &'a prw_dev::parts::Fact {
    head.facts
        .iter()
        .find(|f| f.what == what)
        .unwrap_or_else(|| panic!("no fact \"{what}\""))
}

pub fn ensure_host_built() {
    static BUILT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        let release = repo.join("target/release/pr-watch-session");
        let debug = repo.join("target/debug/pr-watch-session");
        if release.is_file() || debug.is_file() {
            return;
        }
        let status = std::process::Command::new(prw_dev::program::Program::cargo())
            .args(["build", "-p", "prw-host", "--manifest-path"])
            .arg(repo.join("Cargo.toml"))
            .status()
            .unwrap();
        assert!(status.success(), "cargo build -p prw-host failed");
    });
}

pub fn short_sock_root(base: &Path, tag: &str) -> PathBuf {
    let leaf = format!("prw-{tag}-{}", std::process::id());
    let short = Path::new("/tmp").join(&leaf);
    let _ = fs::remove_dir_all(&short);
    if fs::create_dir_all(&short).is_ok() {
        return short;
    }
    let fallback = base.join(&leaf);
    let _ = fs::remove_dir_all(&fallback);
    fs::create_dir_all(&fallback).unwrap();
    fallback
}
