use super::*;

#[test]
fn a_slot_gives_the_pictures_it_holds_to_change_and_any_other_thing_gives_none() {
    let mut read = vec![Picture::default()];
    Pictures::found(&mut read)[0].behind_main = true;
    assert!(read[0].behind_main);
    assert!(Pictures::found(&mut ()).is_empty());
}
