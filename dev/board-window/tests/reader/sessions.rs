use jiff::Timestamp;
use prw_dev::cmds::devhome::DevHome;
use prw_dev::reader::sessions::{cloud_sessions, Dirs};
use prw_dev::reader::Kept;
use std::fs;

#[test]
fn cloud_sessions_reads_worker_key_and_falls_back_to_how() {
    let dir = std::env::temp_dir().join(format!("prw-cloud-sessions-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tools = dir.join("dev");
    let sessions = DevHome::of(&tools).join("sessions");
    fs::create_dir_all(&sessions).unwrap();

    fs::write(
        sessions.join("20261210-004000-build.txt.cloud"),
        "1700000000\nrefactor\n",
    )
    .unwrap();
    fs::write(
        sessions.join("20261210-004000-build.txt.how"),
        "build · opus medium\nrefactor\n",
    )
    .unwrap();

    fs::write(
        sessions.join("20261210-004100-build.txt.cloud"),
        "1700000060\nrefactor2\n",
    )
    .unwrap();
    fs::write(
        sessions.join("20261210-004100-build.txt.how"),
        "build · opus medium\nrefactor\n",
    )
    .unwrap();

    fs::write(
        sessions.join("20261210-004200-build.txt.cloud"),
        "1700000120\n",
    )
    .unwrap();
    fs::write(
        sessions.join("20261210-004200-build.txt.how"),
        "build · opus medium\nbugs\n",
    )
    .unwrap();

    let dirs = Dirs {
        claude: dir.clone(),
        home: dir.clone(),
        clone: dir.clone(),
        work: dir.clone(),
        tools,
    };
    let now = Timestamp::from_second(1700000300).unwrap();
    let got = cloud_sessions(&mut Kept::default(), &dirs, &[], now, &[]);
    let _ = fs::remove_dir_all(&dir);
    let lanes: Vec<&str> = got.iter().map(|s| s.lane.as_str()).collect();
    assert_eq!(lanes, vec!["refactor", "refactor2", "bugs"]);
}
