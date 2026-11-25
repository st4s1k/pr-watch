use super::*;

#[test]
fn the_merge_drivers_are_the_programs_own_parts() {
    let pairs = Clash::drivers(Path::new("/t"));
    let lines: Vec<&String> = pairs
        .iter()
        .filter(|pair| pair.contains(".driver=/"))
        .collect();
    assert_eq!(lines, ["merge.changelog.driver=/t/board-window/target/release/prw-dev run changelog-merge %O %A %B", "merge.ratchet.driver=/t/board-window/target/release/prw-dev run ratchet-merge %O %A %B"]);
}
