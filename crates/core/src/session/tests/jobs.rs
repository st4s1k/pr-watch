use super::*;
use std::fs::{self, File, FileTimes};

fn folder(name: &str) -> StateDir {
    let dir =
        StateDir::new(std::env::temp_dir().join(format!("prw-jobs-{name}-{}", std::process::id())));
    let _ = fs::remove_dir_all(dir.join(""));
    fs::create_dir_all(dir.join("jobs")).unwrap();
    dir
}

fn write(dir: &StateDir, path: &str, age_days: u64) {
    let file = dir.join("jobs").join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let file = File::create(file).unwrap();
    let when = SystemTime::now() - Duration::from_secs(age_days * 86_400);
    file.set_times(FileTimes::new().set_modified(when)).unwrap();
}

#[test]
fn a_job_folder_goes_after_the_keep_days_by_its_newest_file() {
    let dir = folder("age");
    write(&dir, "old/a.txt", 8);
    write(&dir, "mixed/a.txt", 9);
    write(&dir, "mixed/deep/b.txt", 1);
    write(&dir, "new/a.txt", 6);
    let gone = JobFolders::new(&dir).prune(SystemTime::now(), 7, &HashSet::new());
    assert_eq!(gone, 1);
    assert!(!dir.join("jobs").join("old").exists());
    assert!(dir.join("jobs").join("mixed").exists());
    assert!(dir.join("jobs").join("new").exists());
    let _ = fs::remove_dir_all(dir.join(""));
}

#[test]
fn the_folder_of_a_running_session_stays_at_any_age() {
    let dir = folder("live");
    write(&dir, "run/a.txt", 30);
    write(&dir, "done/a.txt", 30);
    let live = HashSet::from(["run".to_string()]);
    assert_eq!(JobFolders::new(&dir).prune(SystemTime::now(), 7, &live), 1);
    assert!(dir.join("jobs").join("run").exists());
    assert!(!dir.join("jobs").join("done").exists());
    let _ = fs::remove_dir_all(dir.join(""));
}
