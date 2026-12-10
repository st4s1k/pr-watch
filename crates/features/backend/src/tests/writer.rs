use std::path::Path;

use super::*;

#[test]
fn a_write_that_panics_leaves_the_writer_running() {
    let db = prw_store::store::open(Path::new(":memory:")).unwrap();
    let writer = DbWriter::from_db(db).unwrap();

    let panicked = writer.write_blocking(|_| -> i64 { panic!("bad write") });
    let after = writer.write_blocking(|_| 7);

    assert!(matches!(panicked, Err(Write::Dropped)));
    assert!(matches!(after, Ok(7)));
}
