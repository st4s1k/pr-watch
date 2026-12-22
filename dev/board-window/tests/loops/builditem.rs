use prw_dev::loops::builditem::cloud_prefix;
use std::process::Command;

#[test]
fn every_lanes_cloud_branch_passes_git_check_ref_format() {
    for lane in ["", "tools", "bugs", "tests", "app", "testfix"] {
        let branch = format!("{}-1", cloud_prefix(lane, "an-item"));
        let ok = Command::new("git")
            .args(["check-ref-format", &format!("refs/heads/{branch}")])
            .status()
            .unwrap()
            .success();
        assert!(ok, "lane {lane:?}: {branch}");
    }
}

#[test]
fn the_main_queue_gets_the_queue_lane_name() {
    assert_eq!(cloud_prefix("", "x"), "cloud/queue/x");
    assert_eq!(cloud_prefix("tools", "x"), "cloud/tools/x");
}
