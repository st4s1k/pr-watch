use crate::common::pixels;
use eframe::egui::{vec2, Order, Rect};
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
    Reading::parse([12.0, 9.0, 7.0], 10, 20.0, &texts)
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
    Harness::builder()
        .allow_missing_glyphs()
        .with_context_setup(prw_dev::fonts::Fonts::install)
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
73445 458.2 1875488 rustc            /Users/x/.rustup/toolchains/stable/bin/rustc --crate-name prw_dev --out-dir /Users/x/.pr-watch-dev/prw-builds/fix/dev/board-window/target/debug/deps
73446  60.0 800000 rustc            /Users/x/.rustup/toolchains/stable/bin/rustc --crate-name prw_ui --out-dir /Users/x/.pr-watch-dev/prw-builds/fix/target/debug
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

fn read_full() -> Reading {
    let texts = Texts {
        ps: PS.into(),
        vm_stat: "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages wired down: 296144.\nPages purgeable: 7865.\nAnonymous pages: 916239.\nPages occupied by compressor: 525283.\n".into(),
        sysctl: "hw.memsize: 34359738368\nvm.swapusage: total = 7168.00M  used = 5879.19M  free = 1288.81M  (encrypted)\nkern.memorystatus_vm_pressure_level: 2\n".into(),
        df_main: "Filesystem 1024-blocks Used Available Capacity iused ifree %iused Mounted on\n/dev/disk3s3s1 482797652 13432920 86815616 14% 486811 868156160 0% /\n".into(),
        df_builds: None,
    };
    Reading::parse([57.9, 41.2, 30.5], 10, 20.0, &texts)
}

#[test]
fn the_open_panel_lists_each_part_and_a_program_once_in_each_top_list() {
    let mut h = meter_with(read_full, 1400.0);
    press_meter(&mut h);
    until(&mut h, "fseventsd memory");
    for label in [
        "Load",
        "CPU",
        "Memory",
        "What we run",
        "Disks",
        "Builds disk",
        "not mounted",
        "Pressure",
        "warning",
        "All of ours",
        "rustc fix",
        "\u{d7}3",
    ] {
        assert!(h.query_all_by_label(label).count() >= 1, "no {label}");
    }
    assert_eq!(h.query_all_by_label("plugin-container").count(), 2);
    if let Ok(folder) = std::env::var("BOARD_PICTURES") {
        h.run_steps(2);
        let at = h.ctx.memory(|m| {
            m.layer_ids()
                .filter(|l| l.order == Order::Foreground)
                .filter_map(|l| m.area_rect(l.id))
                .fold(Rect::NOTHING, eframe::egui::Rect::union)
        });
        let (w, high) = (
            pixels((at.max.x + 24.0) * 2.0),
            pixels((at.max.y + 24.0) * 2.0),
        );
        let img = h.render().expect("render");
        image::imageops::crop_imm(&img, 0, 0, w, high)
            .to_image()
            .save(format!("{folder}/load-panel.png"))
            .expect("save");
    }
}
