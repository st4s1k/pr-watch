use prw_types::failure::refused;

use super::*;

#[test]
fn the_fix_errors_keep_their_words() {
    assert_eq!(Error::NoPr.to_string(), "which PR?");
    assert_eq!(
        Error::NotYours("api#1".into()).to_string(),
        "api#1 is not one of your open PRs"
    );
    assert_eq!(
        Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
        "s1 is not kept"
    );
    assert_eq!(Error::from(refused("kept")).to_string(), "kept");
    let bad = "nonsense".parse::<prw_types::prkey::PrKey>().unwrap_err();
    let said = bad.to_string();
    assert_eq!(Error::from(bad).to_string(), said);
}
