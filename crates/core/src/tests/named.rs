use proptest::prelude::*;

use crate::named::Named;
use crate::reach::Reach;
use crate::slack::Fail;
use prw_types::ticketkey::TicketKey;

#[test]
fn extracts_deduped_pull_urls_from_slack_and_bare_links() {
    let first = Named::of(
        "see <https://git.example.test/acme/shop/pull/12|the fix> and <https://git.example.test/acme/shop/pull/12>",
    );
    assert_eq!(first.pulls.len(), 1);
    assert_eq!(first.pulls[0].0.host, "git.example.test");
    assert_eq!(first.pulls[0].0.repo.as_str(), "acme/shop");
    assert_eq!(first.pulls[0].1.get(), 12);

    let second = Named::of(
        "https://git.example.test/acme/shop/pull/7/files and <https://git.example.test/acme/shop/pull/7#discussion_r1|a comment>",
    );
    assert_eq!(second.pulls.len(), 1);
    assert_eq!(second.pulls[0].1.get(), 7);

    let none = Named::of(
        "<https://git.example.test/acme/shop/issues/3> and <https://git.example.test/acme/pull/3>",
    );
    assert!(none.pulls.is_empty());
}

#[test]
fn extracts_word_bounded_ticket_keys_skipping_mentions() {
    let listed = Named::of("PRJ-12 is done, see (PRJ-13), PRJ-12 again and AB_C2-7.");
    let keys: Vec<&str> = listed.tickets.iter().map(TicketKey::as_str).collect();
    assert_eq!(keys, ["PRJ-12", "PRJ-13", "AB_C2-7"]);

    let rejected = Named::of("prj-12 XPRJ-12a PRJ-12-fix my_PRJ-12 PRJ- -12 1PRJ-3");
    assert!(rejected.tickets.is_empty(), "{:?}", rejected.tickets);

    let linked = Named::of("<https://jira.example.test/browse/PRJ-12|PRJ-14 broke>");
    let linked_keys: Vec<&str> = linked.tickets.iter().map(TicketKey::as_str).collect();
    assert_eq!(linked_keys, ["PRJ-12", "PRJ-14"]);

    let mentions = Named::of("<@UAB-12> and <#CAB-12> and <!AB-12>");
    assert!(mentions.tickets.is_empty(), "{:?}", mentions.tickets);

    let empty = Named::of("");
    assert!(empty.pulls.is_empty() && empty.tickets.is_empty());

    let escaped = Named::of("&lt;PRJ-12&gt;");
    let escaped_keys: Vec<&str> = escaped.tickets.iter().map(TicketKey::as_str).collect();
    assert_eq!(escaped_keys, ["PRJ-12"]);
}

proptest! {
    #[test]
    fn prop_every_returned_ticket_key_is_valid_unique_and_in_text(text in ".*") {
        let named = Named::of(&text);
        let mut seen = std::collections::HashSet::new();
        for key in &named.tickets {
            prop_assert!(key.as_str().parse::<TicketKey>().is_ok());
            prop_assert!(text.contains(key.as_str()));
            prop_assert!(seen.insert(key.as_str().to_string()));
        }
    }
}

#[test]
fn fail_display_prints_line() {
    let cases = [
        (Fail::NoToken("no token".into()), "no token"),
        (Fail::Refused("refused".into()), "refused"),
        (Fail::Scope("missing scope".into()), "missing scope"),
        (
            Fail::Limited {
                wait: 30,
                line: "wait 30 s".into(),
            },
            "wait 30 s",
        ),
        (
            Fail::Network {
                reach: Reach::Offline,
                line: "offline".into(),
            },
            "offline",
        ),
        (
            Fail::Failed {
                code: "bad".into(),
                line: "failed".into(),
            },
            "failed",
        ),
    ];
    for (fail, expected) in cases {
        assert_eq!(fail.to_string(), expected);
    }
}
