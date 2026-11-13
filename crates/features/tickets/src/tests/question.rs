use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert_eq!(prw_core::state::sound::<Question>(), Ok(()));
}
