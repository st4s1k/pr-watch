use super::*;

#[test]
fn cursor_query_counts_single_multiple_split_and_non_matches() {
    let mut reply = CursorReply::new();
    assert_eq!(reply.feed(b"hello world"), 0);
    assert_eq!(reply.feed(b"\x1b[6n"), 1);
    assert_eq!(reply.feed(b"a\x1b[6nb\x1b[6nc"), 2);

    assert_eq!(reply.feed(b"\x1b["), 0);
    assert_eq!(reply.feed(b"6n"), 1);

    assert_eq!(reply.feed(b"\x1b"), 0);
    assert_eq!(reply.feed(b"[6"), 0);
    assert_eq!(reply.feed(b"n"), 1);

    assert_eq!(reply.feed(b"\x1b[5n\x1b[6m"), 0);
}
