use egui::{Color32, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::loadpanel::LoadPanel;
use prw_ui::loadreading::{Reading, Texts};
use prw_ui::memory::{Memory, Pressure};
use prw_ui::space::Space;
use prw_ui::whole::Whole;
use std::time::{Duration, Instant};

const VM_STAT: &str = "\
Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                                     6653.
Pages active:                                 614412.
Pages inactive:                               611454.
Pages wired down:                             296144.
Pages purgeable:                                7865.
Anonymous pages:                              916239.
Pages occupied by compressor:                 525283.
";

const SYSCTL: &str = "\
hw.memsize: 34359738368
vm.swapusage: total = 7168.00M  used = 5879.19M  free = 1288.81M  (encrypted)
kern.memorystatus_vm_pressure_level: 2
";

const DF: &str = "\
Filesystem     1024-blocks      Used Available Capacity iused     ifree %iused  Mounted on
/dev/disk3s3s1   482797652  13432920  86815616    14%  486811 868156160    0%   /
";

fn ps(fseventsd_kb: u64) -> String {
    format!(
        "  PID  %CPU    RSS UCOMM            ARGS\n    1  50.0  20880 launchd          /sbin/launchd\n  36 100.0 {fseventsd_kb} fseventsd        /System/fseventsd\n"
    )
}

fn texts(fseventsd_kb: u64) -> Texts {
    Texts {
        ps: ps(fseventsd_kb),
        vm_stat: VM_STAT.into(),
        sysctl: SYSCTL.into(),
        df_main: DF.into(),
        df_builds: None,
    }
}

#[test]
fn memory_is_what_activity_monitor_calls_used() {
    let m = Memory::parse(VM_STAT, SYSCTL).unwrap();
    let page = 16384u64;
    let used = (916239 - 7865 + 296144 + 525283) * page;
    assert_eq!(
        (m.total, m.used, m.free()),
        (34359738368, used, 34359738368 - used)
    );
}

#[test]
fn swap_and_pressure_come_from_the_sysctl_lines() {
    let m = Memory::parse(VM_STAT, SYSCTL).unwrap();
    assert_eq!(m.swap_total, 7168 * 1024 * 1024);
    assert_eq!(m.swap_used, Whole::unsigned(5879.19 * (1024.0 * 1024.0)));
    assert_eq!(m.pressure, Pressure::Warning);
    assert_eq!(Pressure::of(1), Pressure::Normal);
    assert_eq!(Pressure::of(4), Pressure::Critical);
}

#[test]
fn memory_that_cannot_be_read_is_none() {
    assert!(Memory::parse("", SYSCTL).is_none());
    assert!(Memory::parse(VM_STAT, "").is_none());
}

#[test]
fn a_disk_has_total_free_and_used_from_df() {
    let s = Space::parse(DF).unwrap();
    assert_eq!(
        (s.total, s.free, s.used()),
        (
            482797652 * 1024,
            86815616 * 1024,
            (482797652 - 86815616) * 1024
        )
    );
    assert!(Space::parse("").is_none());
}

#[test]
fn the_reading_is_one_pass_over_the_texts() {
    let r = Reading::parse([12.0, 9.0, 7.0], 10, 20.0, &texts(100), |_| false);
    assert_eq!((r.load, r.cores, r.limit), ([12.0, 9.0, 7.0], 10, 20.0));
    assert!(r.cpu_of_all().is_some_and(|cpu| (cpu - 15.0).abs() < 0.01));
    assert_eq!(r.main.unwrap().free, 86815616 * 1024);
    assert!(r.builds.is_none());
    assert!(r.memory.is_some());
}

#[test]
fn a_ps_that_could_not_be_read_is_no_list_of_programs() {
    let unread = Texts {
        ps: String::new(),
        ..texts(100)
    };
    let r = Reading::parse([1.0; 3], 10, 20.0, &unread, |_| false);
    assert!(r.procs.is_none());
    assert!(r.cpu_of_all().is_none());
}

fn read_without_ps() -> Reading {
    let texts = Texts {
        ps: String::new(),
        ..texts(100)
    };
    Reading::parse([1.0; 3], 10, 20.0, &texts, |_| false)
}

fn read_with_none_of_ours() -> Reading {
    Reading::parse([1.0; 3], 10, 20.0, &texts(100), |_| false)
}

fn open_panel(read: fn() -> Reading) -> Harness<'static, ()> {
    let panel = LoadPanel::without_builds(read);
    let mut harness = prw_ui::kit_harness::builder(
        &prw_ui::theme::SPRING_NIGHT,
        prw_ui::kit_harness::semibold_as_regular,
    )
    .with_size(egui::vec2(700.0, 700.0))
    .build_ui(move |ui| panel.show(&ui.button("Load")));
    harness.get_by_label("Load").click();
    let by = Instant::now();
    while harness.query_by_label("What we run").is_none() {
        assert!(by.elapsed() < Duration::from_mins(1), "nothing was drawn");
        std::thread::sleep(Duration::from_millis(5));
        harness.run_steps(1);
    }
    harness
}

fn ink_of(harness: &Harness<'static, ()>, words: &str) -> Vec<Color32> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == words => {
                Some(text.galley.job.sections[0].format.color)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_panel_with_no_list_of_programs_says_not_read_under_both_heads() {
    let harness = open_panel(read_without_ps);
    let amber = prw_ui::theme::SPRING_NIGHT.amber;
    assert_eq!(ink_of(&harness, "not read"), [amber, amber]);
    let ours = harness.get_by_label("What we run").rect().top();
    let rest = harness.get_by_label("Rest of the Mac").rect().top();
    let said: Vec<f32> = harness
        .query_all_by_label("not read")
        .map(|node| node.rect().top())
        .collect();
    assert!(ours < said[0] && said[0] < rest && rest < said[1]);
    assert!(harness.query_by_label("All cores").is_none());
    assert!(harness.query_by_label("Nothing of ours runs").is_none());
}

#[test]
fn a_panel_with_programs_but_none_of_ours_says_so() {
    let harness = open_panel(read_with_none_of_ours);
    harness.get_by_label("Nothing of ours runs");
    harness.get_by_label("All cores");
    assert!(harness.query_by_label("not read").is_none());
}

#[test]
fn loadreading_has_no_unsafe_code_and_forbids_unsafe_code() {
    crate::loadmeter::assert_no_unsafe_code(
        "loadreading.rs",
        include_str!("../src/loadreading.rs"),
    );
}

#[cfg(unix)]
#[test]
fn read_with_reads_live_load_averages() {
    let reading = Reading::read_with(|_, _| String::new(), None, None, |_| false);
    assert!(reading.cores >= 1);
    assert!(reading.limit > 0.0);
    assert!(reading.load.iter().all(|v| v.is_finite() && *v >= 0.0));
}
