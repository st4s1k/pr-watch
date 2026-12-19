use prw_types::PrNumber;

use super::*;

#[test]
fn rebaseline_formatting_covers_moved_pairs_and_none() {
    assert_eq!(
        RebaselineRule::moved_line("orders", PrNumber::new(301), "aaaa111", "bbbb222"),
        "the head moved to bbbb222: stop reading and end this pass now with `pr-watch review end-pass orders 301 \
         --head aaaa111 --no-mark`; the next pass reads the new head\n"
    );
    assert_eq!(
        RebaselineRule::not_compared("no merge base"),
        "after the rebase: not compared (no merge base)\n"
    );
    assert_eq!(
        RebaselineRule::format_pairs(&[('=', "1: a = b one".into()), ('=', "2: c = d two".into())]),
        "after the rebase: no patch changed\n  1: a = b one\n  2: c = d two\n"
    );
    assert_eq!(
        RebaselineRule::format_pairs(&[('=', "1: a = b one".into()), ('!', "2: c ! d two".into())]),
        "after the rebase: these patches changed\n  2: c ! d two\n"
    );
    assert_eq!(
        RebaselineRule::format_pairs(&[]),
        "after the rebase: not compared (no commits to compare)\n"
    );
}
