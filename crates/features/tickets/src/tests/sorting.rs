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
}
