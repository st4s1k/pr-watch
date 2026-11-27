use super::*;
use crate::store;
use std::path::Path;

#[test]
fn a_claim_keeps_a_second_run_out_until_it_is_released_or_its_run_is_long_gone() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let replies = Replies::on(&conn);
    replies.put("orders#167", "t-1", "Done.", 100).unwrap();
    let id = replies.draft("orders#167", "t-1").unwrap().unwrap().id;
    let claim = |now| replies.claim("orders#167", "t-1", id, now).unwrap();

    assert!(claim(1000));
    assert!(!claim(1001));
    replies.release("orders#167", "t-1").unwrap();
    assert!(claim(1002));
    assert!(claim(1002 + CLAIM_LASTS), "a run that died holds nothing");
    replies.release("orders#167", "t-1").unwrap();
    replies.posted(id).unwrap();
    assert!(!claim(1003), "a posted reply is nobody's to post");
}
