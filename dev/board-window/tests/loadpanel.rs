use crate::common::Cutout;
use eframe::egui::{vec2, Order, Pos2, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::loadmeter::{draw, Meter};
use prw_dev::loadpanel::LoadPanel;
use prw_dev::loadreading::{Reading, Texts};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn sample() -> Reading {
    let ps = "  PID  %CPU    RSS UCOMM            ARGS\n 1  50.0  20880 launchd          /sbin/launchd\n";
    let texts = Texts {
        ps: ps.into(),
        vm_stat: String::new(),
        sysctl: String::new(),
        df_main: String::new(),
        df_builds: None,
    };
    Reading::parse([12.0, 9.0, 7.0], 10, 20.0, &texts, |name| {
        prw_core::cli::Cli::parse(name).is_some()
    })
}

macro_rules! counted {
    ($calls:ident, $read:ident) => {
        static $calls: AtomicUsize = AtomicUsize::new(0);
        fn $read() -> Reading {
            $calls.fetch_add(1, Ordering::SeqCst);
            sample()
        }
    };
}

counted!(CLOSED, read_closed);
counted!(TOGGLED, read_toggled);

static GATE: AtomicBool = AtomicBool::new(false);
fn read_slow() -> Reading {
    while !GATE.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(5));
    }
    sample()
}

fn meter_with(read: fn() -> Reading, high: f32) -> Harness<'static> {
    let panel = LoadPanel::new(read);
    prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
        .allow_missing_glyphs()
        .with_size(vec2(700.0, high))
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| {
            let at = draw(
                ui,
                Some(Meter {
                    load: 12.0,
                    cores: 10,
                    limit: 20.0,
                }),
                true,
            );
            panel.show(&at);
        })
}

fn press_meter(h: &mut Harness<'static>) {
    h.get_by_label("\u{b7} 10 cores").click();
    h.run_steps(2);
}

fn until(h: &mut Harness<'static>, shown: &str) {
    let by = Instant::now();
    while h.query_by_label(shown).is_none() {
        assert!(
            by.elapsed() < Duration::from_secs(5),
            "{shown} never showed"
        );
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
}

#[test]
fn a_closed_panel_reads_nothing() {
    let mut h = meter_with(read_closed, 900.0);
    h.run_steps(5);
    std::thread::sleep(Duration::from_millis(100));
    h.run_steps(2);
    assert_eq!(CLOSED.load(Ordering::SeqCst), 0);
    assert!(h.query_by_label("Memory").is_none());
}

#[test]
fn a_press_on_the_meter_opens_the_panel_and_a_second_press_closes_it() {
    let mut h = meter_with(read_toggled, 900.0);
    press_meter(&mut h);
    until(&mut h, "Memory");
    assert!(TOGGLED.load(Ordering::SeqCst) >= 1);
    press_meter(&mut h);
    h.run_steps(2);
    assert!(h.query_by_label("Memory").is_none());
}

#[test]
fn the_panel_says_it_reads_until_the_first_answer() {
    let mut h = meter_with(read_slow, 900.0);
    press_meter(&mut h);
    h.get_by_label("Reading\u{2026}");
    assert!(h.query_by_label("Memory").is_none());
    GATE.store(true, Ordering::SeqCst);
    until(&mut h, "Memory");
    assert!(h.query_by_label("Reading\u{2026}").is_none());
}

const PS: &str = "\
  PID  %CPU    RSS UCOMM            ARGS
73445 458.2 1875488 rustc            /Users/x/.rustup/toolchains/stable/bin/rustc --crate-name prw_dev --out-dir /Volumes/prw-work/pr-watch-work.noindex/fix/dev/board-window/target/debug/deps
73446  60.0 800000 rustc            /Users/x/.rustup/toolchains/stable/bin/rustc --crate-name prw_ui --out-dir /Volumes/prw-work/pr-watch-work.noindex/fix/target/debug
73447   2.0  90000 cargo            /Users/x/.rustup/toolchains/stable/bin/cargo build --manifest-path=/Users/x/Workspace/pr-watch-work.noindex/load-panel/Cargo.toml
94024  11.9 728864 2.1.330          claude --settings /x.json --continue
56924   0.1 360944 2.1.331          claude -p # Who does what
10328   0.6 395664 2.1.331          claude -p # Who does what
 2043  12.9 198848 agy              /Applications/Gemini.app/Contents/Helpers/agy --hub
97138   1.0 170352 prw-dev          /Applications/PR Watch (Devboard).app/Contents/MacOS/prw-dev /Users/x/Workspace/pr-watch/dev 0,33
36736   2.7 1036944 plugin-container /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -isForBrowser
36779   0.4 231440 plugin-container /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -isForBrowser
36780   0.3 197488 plugin-container /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -isForBrowser
36607   4.6 447424 firefox          /Applications/Firefox.app/Contents/MacOS/firefox -foreground
41662   3.0 561712 idea             /Users/x/Applications/IntelliJ IDEA.app/Contents/MacOS/idea
47040   0.0 339984 Gemini           /Applications/Gemini.app/Contents/MacOS/Gemini
  581   9.5   8832 opendirectoryd   /usr/libexec/opendirectoryd
36608  20.1 3100000 fseventsd        /System/Library/Frameworks/CoreServices.framework/fseventsd
";

fn reading_with_load(load: [f32; 3]) -> Reading {
    let texts = Texts {
        ps: PS.into(),
        vm_stat: "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages wired down: 296144.\nPages purgeable: 7865.\nAnonymous pages: 916239.\nPages occupied by compressor: 525283.\n".into(),
        sysctl: "hw.memsize: 34359738368\nvm.swapusage: total = 7168.00M  used = 5879.19M  free = 1288.81M  (encrypted)\nkern.memorystatus_vm_pressure_level: 2\n".into(),
        df_main: "Filesystem 1024-blocks Used Available Capacity iused ifree %iused Mounted on\n/dev/disk3s3s1 482797652 13432920 86815616 14% 486811 868156160 0% /\n".into(),
        df_builds: None,
    };
    Reading::parse(load, 10, 20.0, &texts, |name| {
        prw_core::cli::Cli::parse(name).is_some()
    })
}

fn read_full() -> Reading {
    reading_with_load([29.0, 22.0, 18.0])
}

fn read_near() -> Reading {
    reading_with_load([14.0, 11.0, 9.0])
}

fn read_quiet() -> Reading {
    reading_with_load([4.0, 3.0, 2.0])
}

fn y_of(h: &Harness<'static>, label: &str) -> f32 {
    h.get_by_label(label).rect().min.y
}

#[test]
fn the_answer_line_matches_load_above_near_and_under_the_limit() {
    let mut busy = meter_with(read_full, 1400.0);
    press_meter(&mut busy);
    until(&mut busy, "Memory");
    busy.get_by_label("Busy \u{b7} runners hold new work");
    busy.get_by_label("Load 29.0 on 10 cores. Runners wait above 20.");
    busy.get_by_label("Mostly: rustc fix, agy");

    let mut near = meter_with(read_near, 1400.0);
    press_meter(&mut near);
    until(&mut near, "Memory");
    near.get_by_label("Fine");

    let mut quiet = meter_with(read_quiet, 1400.0);
    press_meter(&mut quiet);
    until(&mut quiet, "Memory");
    quiet.get_by_label("Quiet");
}

#[test]
fn totals_are_last_in_their_section_and_program_rows_are_sorted_by_cpu() {
    let mut h = meter_with(read_full, 1400.0);
    press_meter(&mut h);
    until(&mut h, "All cores");
    assert!(h.query_by_label("fseventsd memory").is_none());

    let what_we_run = y_of(&h, "What we run");
    let rustc = y_of(&h, "rustc fix");
    let agy = y_of(&h, "agy");
    let claude = y_of(&h, "claude");
    let cargo = y_of(&h, "cargo load-panel");
    let prw_dev = y_of(&h, "prw-dev");
    let all_of_ours = y_of(&h, "All of ours");
    let rest = y_of(&h, "Rest of the Mac");
    let fseventsd = y_of(&h, "fseventsd");
    let opendirectoryd = y_of(&h, "opendirectoryd");
    let firefox = y_of(&h, "firefox");
    let plugin = y_of(&h, "plugin-container");
    let idea = y_of(&h, "idea");
    let all_cores = y_of(&h, "All cores");

    assert!(what_we_run < rustc);
    assert!(rustc < agy);
    assert!(agy < claude);
    assert!(claude < cargo);
    assert!(cargo < prw_dev);
    assert!(prw_dev < all_of_ours);
    assert!(all_of_ours < rest);
    assert!(rest < fseventsd);
    assert!(fseventsd < opendirectoryd);
    assert!(opendirectoryd < firefox);
    assert!(firefox < plugin);
    assert!(plugin < idea);
    assert!(idea < all_cores);

    assert!(h.query_all_by_label("Memory").count() >= 1);
    assert!(h.query_all_by_label("Disks").count() >= 1);

    if let Ok(folder) = std::env::var("BOARD_PICTURES") {
        save_picture(&mut h, &format!("{folder}/load-panel.png"));
        let mut light = meter_with_palette(read_full, 1400.0, &prw_ui::themes::LIGHT);
        press_meter(&mut light);
        until(&mut light, "All cores");
        save_picture(&mut light, &format!("{folder}/load-panel-light.png"));
    }
}

fn meter_with_palette(
    read: fn() -> Reading,
    high: f32,
    palette: &'static prw_ui::theme::Palette,
) -> Harness<'static> {
    let panel = LoadPanel::new(read);
    prw_ui::kit_harness::builder(palette, prw_dev::fonts::Fonts::install)
        .allow_missing_glyphs()
        .with_size(vec2(700.0, high))
        .with_pixels_per_point(2.0)
        .build_ui(move |ui| {
            let at = draw(
                ui,
                Some(Meter {
                    load: 29.0,
                    cores: 10,
                    limit: 20.0,
                }),
                true,
            );
            panel.show(&at);
        })
}

fn save_picture(h: &mut Harness<'static>, path: &str) {
    h.run_steps(2);
    let at = h.ctx.memory(|m| {
        m.layer_ids()
            .filter(|l| l.order == Order::Foreground)
            .filter_map(|l| m.area_rect(l.id))
            .fold(Rect::NOTHING, eframe::egui::Rect::union)
    });
    let upto = Rect::from_min_max(Pos2::ZERO, at.max + vec2(24.0, 24.0));
    let img = h.render().expect("render");
    Cutout::image(upto, 2.0, &img)
        .expect("the panel lies outside the picture")
        .save(path)
        .expect("save");
}

fn read_no_ps() -> Reading {
    let texts = Texts {
        ps: String::new(),
        vm_stat: String::new(),
        sysctl: String::new(),
        df_main: String::new(),
        df_builds: None,
    };
    Reading::parse([4.0, 3.0, 2.0], 10, 20.0, &texts, |_| false)
}

#[test]
fn a_ps_that_could_not_be_read_is_said_and_not_shown_as_nothing_running() {
    let panel = LoadPanel::without_builds(read_no_ps);
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .allow_missing_glyphs()
            .with_size(vec2(700.0, 900.0))
            .build_ui(move |ui| {
                let meter = Meter {
                    load: 16.3,
                    cores: 10,
                    limit: 16.0,
                };
                panel.show(&draw(ui, Some(meter), true));
            });
    press_meter(&mut h);
    until(&mut h, "Rest of the Mac");
    let unread = ["What we run", "Rest of the Mac", "Memory"];
    assert_eq!(h.query_all_by_label("not read").count(), unread.len());
    assert!(h.query_by_label("Nothing of ours runs").is_none());
}
