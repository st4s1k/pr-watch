use super::*;

fn of(day: &str) -> ArchivedDay {
    ArchivedDay::new(Path::new("/orders/state/logs/archive"), "events", day)
}

#[test]
fn a_day_is_expired_past_the_keep_days() {
    let now = clock::parse("2026-11-09").unwrap();
    assert!(!of("2026-11-02").expired(now, 7), "7 days old is kept");
    assert!(of("2026-11-01").expired(now, 7), "8 days old goes");
}

#[test]
fn only_a_file_named_by_a_log_and_a_day_is_an_archived_day() {
    let archive = Path::new("/orders/state/logs/archive");
    let read = |file: &str| {
        ArchivedDay::packed(&archive.join(file)).map(|kept| (kept.name.clone(), kept.day.clone()))
    };
    assert_eq!(
        read("state-machine-2026-11-02.log.gz"),
        Some(("state-machine".into(), "2026-11-02".into()))
    );
    for file in [
        "events-2026-11-02.part",
        "events-not-a-date.log.gz",
        "events.log.gz",
        "é2026-11-0.log.gz",
        "2026-11-02.log.gz",
        ".events-2026-11-02.log.gz.tmp.7.0",
    ] {
        assert_eq!(read(file), None, "{file}");
    }
}

#[test]
fn a_cut_archive_keeps_its_whole_lines_and_takes_the_new_ones() {
    let folder = prw_types::fresh_dir("prw-archivedday-cut");
    let kept = ArchivedDay::new(&folder, "events", "2026-12-08");
    let pack = |text: &str| {
        std::fs::write(kept.part(), text).unwrap();
        kept.pack().unwrap();
    };
    pack("2026-12-08T10:00:00Z a\n");
    let packed = std::fs::read(kept.path(PACKED)).unwrap();
    let cut = [packed.as_slice(), &packed[..packed.len() / 2]].concat();
    std::fs::write(kept.path(PACKED), cut).unwrap();
    pack("2026-12-08T11:00:00Z b\n");
    let text = kept.text().unwrap();
    assert!(text.starts_with("2026-12-08T10:00:00Z a\n"), "{text}");
    assert!(text.ends_with("\n2026-12-08T11:00:00Z b\n"), "{text}");
    assert!(!kept.part().exists());
}
