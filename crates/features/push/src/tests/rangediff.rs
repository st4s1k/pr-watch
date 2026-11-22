use super::*;

fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn a_span_git_cannot_list_is_unknown_not_merged() {
    let git = Git::find().unwrap();
    let nowhere = Span {
        base: "no-such-base",
        head: "no-such-head",
    };
    assert_eq!(Compared::merges(&git, here(), nowhere), None);
}

#[test]
fn an_empty_span_holds_no_merge() {
    let git = Git::find().unwrap();
    let empty = Span {
        base: "HEAD",
        head: "HEAD",
    };
    assert_eq!(Compared::merges(&git, here(), empty), Some(false));
}
