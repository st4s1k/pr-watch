use std::path::Path;

use super::SortTurn;

#[test]
fn sort_turn_filters_tokens_prefix_paths() {
    for blocked in [
        "tokens",
        "dir/tokens",
        "tokens.json",
        "dir/tokens.json",
        "Tokens-backup/a",
        "~",
        "~/.pr-watch",
        "/",
    ] {
        assert!(
            SortTurn::is_tokens(Path::new(blocked)),
            "expected SortTurn::is_tokens to match {blocked}"
        );
    }
    for allowed in ["token", "token.json", "notes.md", "dir/notes.md"] {
        assert!(
            !SortTurn::is_tokens(Path::new(allowed)),
            "expected SortTurn::is_tokens to allow {allowed}"
        );
    }
    let temp = std::env::temp_dir().join(format!("prw-sort-tokens-{}", std::process::id()));
    let tokens = temp.join("tokens");
    let sibling = temp.join("tickets").join("PRJ-1");
    assert!(
        SortTurn::is_tokens_in(&temp, Some(&tokens)),
        "expected SortTurn::is_tokens_in to block temp state_dir ancestor"
    );
    assert!(
        !SortTurn::is_tokens_in(&sibling, Some(&tokens)),
        "expected SortTurn::is_tokens_in to allow sibling tickets/PRJ-1"
    );
}
