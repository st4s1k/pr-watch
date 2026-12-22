use prw_dev::queue::pictures::named;
use std::path::{Path, PathBuf};

#[test]
fn named_takes_full_paths_only() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let home = Path::new("/Users/you");
    let text = "See `~/.pr-watch-dev/mockups/card/before.png` and after.png (or ~/.pr-watch-dev/mockups/card/after.png).";
    assert_eq!(
        named(text, home),
        vec![
            (
                "~/.pr-watch-dev/mockups/card/before.png".to_string(),
                PathBuf::from("/Users/you/.pr-watch-dev/mockups/card/before.png"),
            ),
            (
                "~/.pr-watch-dev/mockups/card/after.png".to_string(),
                PathBuf::from("/Users/you/.pr-watch-dev/mockups/card/after.png"),
            ),
        ]
    );
}

#[test]
fn named_takes_each_path_once() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let home = Path::new("/Users/you");
    let text = "First ~/.pr-watch-dev/mockups/a.png, then `~/.pr-watch-dev/mockups/a.png` again.";
    assert_eq!(
        named(text, home),
        vec![(
            "~/.pr-watch-dev/mockups/a.png".to_string(),
            PathBuf::from("/Users/you/.pr-watch-dev/mockups/a.png"),
        )]
    );
}

#[test]
fn named_uses_pr_watch_dev_home_when_set() {
    let home = Path::new("/Users/you");
    std::env::set_var("PR_WATCH_DEV_HOME", "/custom/dev");
    let got = named("See ~/.pr-watch-dev/mockups/a.png.", home);
    std::env::remove_var("PR_WATCH_DEV_HOME");
    assert_eq!(
        got,
        vec![(
            "~/.pr-watch-dev/mockups/a.png".to_string(),
            PathBuf::from("/custom/dev/mockups/a.png"),
        )]
    );
}
