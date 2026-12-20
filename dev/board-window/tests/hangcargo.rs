use prw_dev::reader::{hang, Kept};

fn lines(all: &[&str]) -> Vec<String> {
    all.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn a_second_read_with_no_new_log_line_scans_no_lane_again() {
    let mut all = lines(&[
        "2026-11-06 11:34 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 11:47 [bugs]   released v1.0.1",
    ]);
    let mut kept = Kept::default();
    let first = hang::kept_usuals(&mut kept, "bugs", &all, &all);
    let _ = hang::kept_usuals(&mut kept, "tools", &[], &all);
    let scanned = kept.scanned;
    assert_eq!(scanned, 2, "each lane scans once");
    assert_eq!(hang::kept_usuals(&mut kept, "bugs", &all, &all), first);
    assert_eq!(
        hang::kept_usuals(&mut kept, "tools", &[], &all).release,
        13.0
    );
    assert_eq!(kept.scanned, scanned, "no new line: no scan");
    all.extend(lines(&[
        "2026-11-06 12:00 [bugs]   pushed bbbbbbb to main",
        "2026-11-06 12:15 [bugs]   released v1.0.2",
    ]));
    let after = hang::kept_usuals(&mut kept, "bugs", &all, &all);
    assert_eq!(kept.scanned, scanned + 1, "a new release scans its lane");
    assert_eq!(after.release, 14.0, "13 and 15 min: the new middle");
    assert_eq!(after, hang::usuals(&all, &all));
}

#[test]
fn a_lane_with_no_release_takes_the_usual_release_time_of_every_lane() {
    let all: Vec<String> = [
        "2026-11-06 11:34 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 11:47 [bugs]   released v1.0.1",
        "2026-11-06 12:18 [refactor 2]   pushed bbbbbbb to main",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    let own = &all[2..];
    let u = hang::usuals(own, &all);
    assert_eq!(
        u.release, 13.0,
        "no release of its own: the bugs lane's 13 min"
    );
    let moved: Vec<String> = [
        "2026-11-06 11:47 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 12:03 [bugs]   main moved during the cut: cut again at 5c34c61",
        "2026-11-06 12:16 [bugs]   released v1.0.2",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    assert_eq!(
        hang::usuals(&moved, &moved).release,
        14.0,
        "16 and 13 min cuts: the middle, rounded"
    );
}
