use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<Pass>().unwrap();
}

#[test]
fn a_pass_that_is_ending_can_be_stopped_by_you_and_asked_again_by_its_session() {
    let links = Pass::Ending.links();
    let by = |event| {
        links
            .iter()
            .find(|link| link.event == event)
            .map(|link| link.by)
    };
    assert_eq!(by(PassEvent::Stop), Some(&[Who::You][..]));
    assert_eq!(by(PassEvent::End), Some(&[Who::ANY_SESSION][..]));
}
