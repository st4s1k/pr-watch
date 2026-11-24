use super::*;

#[test]
fn where_names_the_repos_and_an_alias_is_what_the_name_adds() {
    assert_eq!(
        Words::where_repos("pricing, platform"),
        ["pricing", "platform"]
    );
    assert_eq!(
        Words::where_repos("`invoices`, `platform` (schema part delegated)"),
        ["invoices", "platform"]
    );
    assert_eq!(
        Words::where_repos("platform #353, merged `50cb52ad`"),
        ["platform"]
    );
    assert_eq!(
        Words::where_repos("platform repo, via `CHANNEL-INVOICES-PLATFORM.md`"),
        ["platform"]
    );
    assert!(Words::where_repos("").is_empty());
    let aliases: Vec<String> = ["acme-platform", "acme-architecture", "acme-pricing"]
        .iter()
        .map(|n| Words::repo_alias("acme-svc-billing", n))
        .collect();
    assert_eq!(aliases, ["platform", "architecture", "pricing"]);
    assert_eq!(Words::repo_alias("acme-invoices", "tools"), "tools");
}

#[test]
fn a_repos_part_of_its_name() {
    let beside = [
        "acme-svc-invoices",
        "acme-orders",
        "acme-platform",
        "acme-platform-team",
        "acme-svc-report-daily-builder",
        "acme-svc-report-weekly-builder",
        "tickets",
        "notes.md",
    ];
    assert_eq!(Words::repo_part("acme-svc-invoices", &beside), "invoices");
    assert_eq!(Words::repo_part("acme-platform", &beside), "platform"); // its whole name starts another: its last word
    assert_eq!(Words::repo_part("acme-platform-team", &beside), "dotnet");
    assert_eq!(
        Words::repo_part("acme-svc-report-daily-builder", &beside),
        "daily-builder"
    ); // "builder" alone would be two repos
    assert_eq!(
        Words::repo_part("acme-invoices", &["tickets", "acme-invoices"]),
        "acme-invoices"
    ); // no neighbour like it
}

#[test]
fn keys_are_whole_and_a_branch_carries_one() {
    assert_eq!(
        Words::keys_in("[ABC-12] and XYZ9-300, not aABC-1 or ABC-1x"),
        ["ABC-12", "XYZ9-300"]
    );
    assert!(Words::is_key("ABC-12") && !Words::is_key("ABC-12 ") && !Words::is_key("A-1"));
    let keys = ["ABC-12".to_string()];
    assert_eq!(Words::key_of("feature/ABC-12-retry", &keys), "ABC-12");
    assert_eq!(Words::key_of("feature/ABC-123", &keys), "");
    assert!(
        Words::names_key("[abc-12] Fix", "ABC-12")
            && !Words::names_key("ABC-123", "ABC-12")
            && !Words::names_key("XABC-12", "ABC-12")
    );
    assert_eq!(
        Words::branch_stem("feature/ABC-12-retry", "ABC-12"),
        "feature/ABC-12"
    );
}

#[test]
fn markdown_goes_plain() {
    assert_eq!(Words::plain("**a**  `b`\n c"), "a b c");
    assert_eq!(
        Words::first_clause("0.1.58 → 0.1.60 done; later. more"),
        "0.1.58 → 0.1.60 done"
    );
    assert_eq!(Words::trim_chars(" *: — x -", " *:—-"), "x");
    assert_eq!(Words::short("ABC-102"), "102");
}

#[test]
fn a_hash_is_the_sha_256_of_the_text_in_lowercase_hex() {
    assert_eq!(
        Words::hash("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(Words::hash("abc"), Words::hash("abc"));
    assert_ne!(Words::hash("abc"), Words::hash("abd"));
}
