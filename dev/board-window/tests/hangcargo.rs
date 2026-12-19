use prw_dev::reader::hang;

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
