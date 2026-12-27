use super::*;

#[test]
fn db_and_store_errors_return_exit_code_one() {
    let db_err = Failure::from(rusqlite::Error::InvalidQuery);
    assert_eq!(db_err.code, 1);
    assert!(db_err.store);

    let store_err = usage("cannot read store").as_store();
    assert_eq!(store_err.code, 1);
    assert!(store_err.store);
}
