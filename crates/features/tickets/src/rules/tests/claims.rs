use super::*;

#[test]
fn reach_collects_key_and_its_mine_children_and_detects_story() {
    let rows = [
        ReachRow {
            key: "PRJ-1",
            parent: None,
            mine: true,
        },
        ReachRow {
            key: "PRJ-2",
            parent: Some("PRJ-1"),
            mine: true,
        },
        ReachRow {
            key: "PRJ-3",
            parent: Some("PRJ-1"),
            mine: false,
        },
    ];
    assert_eq!(ReachPlan::reach(&rows, "PRJ-1"), vec!["PRJ-1", "PRJ-2"]);
    assert!(ReachPlan::has_children(&rows, "PRJ-1"));
    assert!(!ReachPlan::has_children(&rows, "PRJ-2"));
}

#[test]
fn own_guard_rejects_bad_key_empty_why_and_story() {
    assert_eq!(
        OwnGuard::validate_input("nonsense", "why"),
        Err(OwnErr::BadKey)
    );
    assert_eq!(
        OwnGuard::validate_input("PRJ-2", "  "),
        Err(OwnErr::EmptyWhy)
    );
    assert_eq!(OwnGuard::validate_input("PRJ-2", "by hand"), Ok(()));
    assert_eq!(OwnGuard::validate_story(true), Err(OwnErr::IsStory));
    assert_eq!(OwnGuard::validate_story(false), Ok(()));
}

#[test]
fn own_guard_reply_keeps_already_claimed_or_says_own_task() {
    assert_eq!(
        OwnGuard::reply("PRJ-2", "PRJ-2: claimed already, by me since now."),
        "PRJ-2: claimed already, by me since now."
    );
    assert!(OwnGuard::reply("PRJ-2", "PRJ-2: claimed.").contains("your own task"));
}

#[test]
fn claim_list_formats_empty_state_and_yield_reason() {
    assert_eq!(
        ClaimList::format_all(&[]),
        "Nothing is claimed. PR Watch may work on every ticket of yours.\n"
    );
    assert_eq!(ClaimList::state_word(true, false), "live");
    assert_eq!(ClaimList::state_word(false, true), "ended");
    assert_eq!(ClaimList::state_word(false, false), "no session");
    let formatted = ClaimList::format_all(&[ClaimRow::Held {
        key: "ABC-1",
        named: "a terminal".into(),
        since: "Thu 19 Nov 14:02".into(),
        state: "no session",
        own: Some("needs a DBA"),
    }]);
    assert_eq!(
        formatted,
        "ABC-1  a terminal  since Thu 19 Nov 14:02  no session  yielded: needs a DBA\n"
    );
}

#[test]
fn claim_message_formats_why_and_take_message_with_or_without_prs() {
    assert_eq!(
        ClaimMessage::claim_why("PRJ-1", Some("by hand")),
        "PRJ-1 is your own task: by hand"
    );
    assert_eq!(ClaimMessage::claim_why("PRJ-1", None), "you claimed PRJ-1");
    assert!(ClaimMessage::take_message("PRJ-1", &[]).contains("PR Watch plans it again"));
    let with_prs = ClaimMessage::take_message("PRJ-1", &[PrNumber::new(206), PrNumber::new(207)]);
    assert!(with_prs.contains("#206, #207"));
    assert!(with_prs.contains("ticket-workflow claim-ticket PRJ-1"));
}

#[test]
fn give_back_plan_refuses_ended_not_yours_and_chooses_hand_step() {
    assert!(GiveBackPlan::ended_refusal("PRJ-1", true, true).is_some());
    assert!(GiveBackPlan::ended_refusal("PRJ-1", false, true).is_none());
    assert_eq!(
        GiveBackPlan::hand_step("PRJ-1", Some(PrNumber::new(138)), false, Who::Check),
        HandStep::PrOpened("a PR of yours opened: #138".into())
    );
    assert_eq!(
        GiveBackPlan::hand_step("PRJ-1", Some(PrNumber::new(138)), false, Who::You),
        HandStep::PrOpened("you gave PRJ-1 back".into())
    );
    assert_eq!(
        GiveBackPlan::hand_step("PRJ-1", None, true, Who::You),
        HandStep::Skip
    );
    assert_eq!(
        GiveBackPlan::hand_step("PRJ-1", None, false, Who::You),
        HandStep::BackOnIt("you let PRJ-1 go".into())
    );
    assert_eq!(
        GiveBackPlan::reply("PRJ-1", &["#138".into()]),
        "PRJ-1: given back. PR Watch looks after #138."
    );
    assert_eq!(
        GiveBackPlan::reply("PRJ-1", &[]),
        "PRJ-1: let go. PR Watch may start on it again."
    );
}

#[test]
fn give_back_reply_formats_multiple_open_prs() {
    assert_eq!(
        GiveBackPlan::reply("PRJ-1", &["#10".into(), "#11".into()]),
        "PRJ-1: given back. PR Watch looks after #10, #11."
    );
}

#[test]
fn take_message_for_claim_without_prs_replans() {
    assert!(ClaimMessage::take_message("PRJ-2", &[]).contains("PR Watch plans it again"));
}

#[test]
fn claim_list_uses_holder_name_for_live_tool() {
    let formatted = ClaimList::format_all(&[ClaimRow::Held {
        key: "PRJ-1",
        named: "the board".into(),
        since: "now".into(),
        state: "no session",
        own: None,
    }]);
    assert_eq!(formatted, "PRJ-1  the board  since now  no session\n");
}

#[test]
fn reach_skips_parent_siblings_of_other_stories() {
    let rows = [ReachRow {
        key: "PRJ-9",
        parent: Some("OTHER"),
        mine: true,
    }];
    assert_eq!(ReachPlan::reach(&rows, "PRJ-1"), vec!["PRJ-1"]);
}

#[test]
fn a_claim_already_held_names_its_ticket_holder_and_since_when() {
    let said = ClaimMessage::already_claimed("PRJ-7", "the ticket board", "2026-12-01 09:00");
    for part in ["PRJ-7", "the ticket board", "2026-12-01 09:00"] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_new_claim_is_confirmed_on_its_ticket() {
    let said = ClaimMessage::claimed_ok("PRJ-7");
    assert!(said.starts_with("PRJ-7: claimed."), "{said}");
}
