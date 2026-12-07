use prw_types::failure::refused;
use prw_types::prkey::PrKey;

use super::*;

#[test]
fn the_merge_errors_keep_their_words() {
    assert_eq!(Error::NoAnswer("no answer".into()).to_string(), "no answer");
    assert_eq!(
        Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
        "s1 is not kept"
    );
    let stored = Error::from(refused("the checkout said no"));
    assert_eq!(stored.to_string(), "the checkout said no");
    let bad = "nonsense".parse::<PrKey>().unwrap_err();
    let said = bad.to_string();
    assert_eq!(Error::from(bad).to_string(), said);
}
