use super::*;

#[test]
fn named_takes_full_paths_only() {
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
