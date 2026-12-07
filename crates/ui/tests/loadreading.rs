use prw_ui::loadreading::{Reading, Texts, GB};
use prw_ui::memory::{Memory, Pressure};
use prw_ui::space::Space;
use prw_ui::theme::SPRING_NIGHT;
use prw_ui::whole::Whole;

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
    assert!((r.cpu_of_all() - 15.0).abs() < 0.01);
    assert_eq!(r.main.unwrap().free, 86815616 * 1024);
    assert!(r.builds.is_none());
    assert!(r.memory.is_some());
}

#[test]
fn fseventsd_is_amber_over_two_gb_and_plain_below() {
    let big = Reading::parse([1.0; 3], 10, 20.0, &texts(3 * 1024 * 1024), |_| false);
    assert_eq!(big.fseventsd(), 3 * GB);
    assert_eq!(big.fseventsd_colour(&SPRING_NIGHT), SPRING_NIGHT.amber);
    let calm = Reading::parse([1.0; 3], 10, 20.0, &texts(500 * 1024), |_| false);
    assert_eq!(calm.fseventsd_colour(&SPRING_NIGHT), SPRING_NIGHT.muted);
    let edge = Reading::parse([1.0; 3], 10, 20.0, &texts(2 * 1024 * 1024), |_| false);
    assert_eq!(edge.fseventsd_colour(&SPRING_NIGHT), SPRING_NIGHT.muted);
}
