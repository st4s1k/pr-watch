use egui::vec2;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::loadmeter::{draw, limit_from, top, Meter};
use prw_ui::loadpanel::LoadPanel;
use prw_ui::loadreading::{Reading, Texts};
use prw_ui::theme::{Tone, SPRING_NIGHT};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn on_ten(load: f32) -> Meter {
    Meter {
        load,
        cores: 10,
        limit: limit_from(None, 10),
    }
}

#[test]
fn the_cells_and_the_colour_follow_the_load() {
    for (load, cells, colour) in [
        (3.0, 2, SPRING_NIGHT.on_chrome_muted),
        (12.0, 6, SPRING_NIGHT.on_chrome_tone(Tone::Amber)),
        (58.0, 10, SPRING_NIGHT.on_chrome_tone(Tone::Red)),
    ] {
        let m = on_ten(load);
        assert_eq!(
            (m.cells(), m.colour_in(&SPRING_NIGHT)),
            (cells, colour),
            "load {load}"
        );
    }
}

#[test]
fn the_hover_line_has_the_numbers_filled_in() {
    assert_eq!(
        on_ten(58.0).tip(None),
        "Mac load: the 1-minute load average, now 58.0.\nThis Mac has 10 cores; one per core is full.\nAbove 20 (twice the cores) a ticket session waits and the runners yield."
    );
}

#[test]
fn top_now_shows_only_above_the_cores() {
    let ps = "100.0 /bin/rustc\n68.4 /usr/bin/idle\n18 idea";
    let line = top(ps);
    assert!(on_ten(12.0)
        .tip(Some(&line))
        .starts_with("Top now:\nrustc 100 %\nidle 68 %\nidea 18 %\n"));
    assert!(!on_ten(8.0).tip(Some(&line)).contains("Top now"));
}

#[test]
fn top_takes_three_by_basename() {
    let ps = "  99.6 /Applications/Foo.app/Contents/foo\n 50.0 /usr/sbin/bar\n 2.0 /x/baz\n 1.0 /x/four\n";
    assert_eq!(top(ps), "foo 100 %\nbar 50 %\nbaz 2 %");
}

#[test]
fn the_limit_follows_the_setting() {
    let m = Meter {
        load: 12.0,
        cores: 10,
        limit: limit_from(Some(30.0), 10),
    };
    assert_eq!(m.cells(), 4);
    assert!(m.tip(None).contains("Above 30 a ticket session waits"));
}

#[test]
fn drawing_it_asks_for_no_frame() {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let mut h = Harness::builder()
        .allow_missing_glyphs()
        .with_size(vec2(600.0, 40.0))
        .build_ui(|ui| {
            draw(ui, Some(on_ten(12.0)), true);
        });
    h.ctx.set_request_repaint_callback(move |_| {
        count.fetch_add(1, Ordering::Relaxed);
    });
    h.run_steps(3);
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}

#[test]
fn zero_or_missing_cores_draws_load_dash() {
    for meter in [
        None,
        Some(Meter {
            load: 12.0,
            cores: 0,
            limit: 0.0,
        }),
    ] {
        let mut h = Harness::builder()
            .allow_missing_glyphs()
            .with_size(vec2(300.0, 40.0))
            .build_ui(move |ui| {
                draw(ui, meter, true);
            });
        h.run_steps(2);
        h.get_by_label("Load -");
    }
}

fn read_with_df_main(df_main: &str) -> Reading {
    let texts = Texts {
        ps: "  PID  %CPU    RSS UCOMM            ARGS\n 1  50.0  20880 launchd          /sbin/launchd\n".into(),
        vm_stat: "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages wired down: 296144.\nPages purgeable: 7865.\nAnonymous pages: 916239.\nPages occupied by compressor: 525283.\n".into(),
        sysctl: "hw.memsize: 34359738368\nvm.swapusage: total = 7168.00M  used = 5879.19M  free = 1288.81M  (encrypted)\nkern.memorystatus_vm_pressure_level: 2\n".into(),
        df_main: df_main.into(),
        df_builds: None,
    };
    Reading::parse([4.0, 3.0, 2.0], 10, 20.0, &texts, |_| false)
}

fn read_main_only() -> Reading {
    read_with_df_main(
        "Filesystem 1024-blocks Used Available Capacity iused ifree %iused Mounted on\n/dev/disk3s3s1 482797652 13432920 86815616 14% 486811 868156160 0% /\n",
    )
}

fn read_without_main() -> Reading {
    read_with_df_main("")
}

fn painted_text_colour(h: &Harness<'static>, needle: &str) -> Option<egui::Color32> {
    h.output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(t) if t.galley.text().contains(needle) => t
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color)
                .filter(|c| *c != egui::Color32::PLACEHOLDER)
                .or(t.override_text_color),
            _ => None,
        })
}

#[test]
fn load_panel_without_builds_omits_builds_disk_and_amber_state() {
    let h = opened(LoadPanel::without_builds(read_main_only));
    let main_node = h.get_by_label_contains("Main ");
    let text = main_node.accesskit_node().label().unwrap_or_default();
    assert!(!text.contains("Builds"), "unexpected Builds in {text:?}");
    assert!(h.query_by_label_contains("Builds").is_none());
    let palette = prw_ui::theme::tokens(&h.ctx);
    assert_eq!(painted_text_colour(&h, "Main "), Some(palette.muted));
}

#[test]
fn load_panel_without_builds_draws_unread_main_disk_in_amber() {
    let h = opened(LoadPanel::without_builds(read_without_main));
    h.get_by_label("Main not read");
    let palette = prw_ui::theme::tokens(&h.ctx);
    assert_eq!(
        painted_text_colour(&h, "Main not read"),
        Some(palette.amber)
    );
}

#[test]
fn load_panel_footer_keeps_vertical_spacing_after_table() {
    let panel = LoadPanel::without_builds(read_main_only);
    let mut h = Harness::builder()
        .allow_missing_glyphs()
        .with_size(vec2(700.0, 900.0))
        .build_ui(move |ui| {
            let at = draw(ui, Some(on_ten(4.0)), true);
            panel.show(&at);
        });
    h.get_by_label("\u{b7} 10 cores").click();
    h.run_steps(2);
    let by = Instant::now();
    while h.query_by_label("Memory").is_none() {
        assert!(by.elapsed() < Duration::from_secs(5), "Memory never showed");
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    let memory = h.get_by_label("Memory").rect();
    let disks = h.get_by_label("Disks").rect();
    assert!(
        disks.min.y - memory.max.y >= prw_ui::theme::ROW_GAP,
        "footer spacing collapsed: memory {memory:?}, disks {disks:?}"
    );
}

fn just_over_the_limit(ps: &str) -> Reading {
    let texts = Texts {
        ps: ps.into(),
        vm_stat: String::new(),
        sysctl: String::new(),
        df_main: String::new(),
        df_builds: None,
    };
    Reading::parse([16.3, 15.0, 14.0], 8, 16.0, &texts, |_| false)
}

fn read_just_over_the_limit() -> Reading {
    just_over_the_limit("")
}

fn read_a_list_that_names_no_program() -> Reading {
    just_over_the_limit("no program here")
}

fn opened(panel: LoadPanel) -> Harness<'static> {
    let mut h = Harness::builder()
        .allow_missing_glyphs()
        .with_size(vec2(700.0, 900.0))
        .build_ui(move |ui| {
            let at = draw(ui, Some(on_ten(4.0)), true);
            panel.show(&at);
        });
    h.get_by_label("\u{b7} 10 cores").click();
    h.run_steps(2);
    let by = Instant::now();
    while h.query_by_label("Memory").is_none() {
        assert!(by.elapsed() < Duration::from_secs(5), "Memory never showed");
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    h
}

#[test]
fn a_busy_panel_never_says_the_load_equals_the_limit() {
    let h = opened(LoadPanel::new(read_just_over_the_limit));
    assert!(h
        .query_by_label_contains("Busy \u{b7} runners hold new work")
        .is_some());
    let node = h.get_by_label_contains("on 8 cores");
    let line = node
        .accesskit_node()
        .label()
        .filter(|words| !words.is_empty())
        .or_else(|| node.accesskit_node().value())
        .unwrap_or_default();
    assert_eq!(line, "Load 16.3 on 8 cores. Runners wait above 16.");
}

#[test]
fn without_builds_the_panel_names_no_runner() {
    let h = opened(LoadPanel::without_builds(read_just_over_the_limit));
    h.get_by_label("Busy");
    h.get_by_label("Load 16.3 on 8 cores.");
    assert!(h.query_by_label_contains("unners").is_none());
}

#[test]
fn a_load_of_nothing_is_a_plain_zero() {
    let h = opened(LoadPanel::without_builds(read_a_list_that_names_no_program));
    h.get_by_label("0\u{a0}%");
}

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

pub(crate) fn assert_no_unsafe_code(file: &str, source: &str) {
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "{file} must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "{file} must forbid unsafe_code"
    );
}

#[test]
fn loadmeter_has_no_unsafe_code_and_forbids_unsafe_code() {
    assert_no_unsafe_code("loadmeter.rs", include_str!("../src/loadmeter.rs"));
}

#[cfg(unix)]
#[test]
fn show_with_reads_live_load_without_fixed_reading() {
    use prw_ui::loadmeter::{show_with, MeterColours, MeterShow, MeterSource};
    use prw_ui::loadpanel::LoadFor;

    let mut h = Harness::builder()
        .allow_missing_glyphs()
        .with_size(vec2(300.0, 40.0))
        .build_ui(|ui| {
            let colours = MeterColours::from_palette(prw_ui::theme::tokens(ui.ctx()));
            show_with(
                ui,
                MeterShow {
                    cores: true,
                    cells: true,
                },
                colours,
                MeterSource {
                    about: LoadFor::Reviews,
                    limit: None,
                    read_reading: read_main_only,
                    run_command: |_, _| String::new(),
                },
            );
        });
    h.run_steps(2);
    assert!(
        h.query_by_label("Load -").is_none(),
        "live Unix loadmeter should read system load instead of falling back to Load -"
    );
    h.get_by_label("Load");
    h.get_by_label_contains("cores");
}
