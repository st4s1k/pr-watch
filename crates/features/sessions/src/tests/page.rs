use super::*;

fn settings() -> Settings {
    Settings::from(serde_json::json!({}))
}

fn record(id: &str, kind: Kind, key: &str, pr: &str, folder: &str) -> Record {
    Record {
        id: id.into(),
        kind,
        key: key.into(),
        pr: pr.into(),
        folder: folder.into(),
        host: id.into(),
        since: 1_000_000,
        began: 1_000_000,
        state: "working".into(),
        ..Record::default()
    }
}

#[test]
fn a_restarted_session_row_shows_its_latest_start() {
    let mut review = record("review-payouts-138", Kind::Review, "", "payouts#138", "");
    review.began = 1_200_000;
    let row = Page::of_record(&review, true, &settings());
    assert_eq!(row["startedAt"], clock::stamp(1_200_000), "{row}");
}

#[test]
fn a_plan_row_names_its_repo_from_its_folder_and_has_both_links() {
    let folder = "/h/.pr-watch/checkouts/tickets/payouts-ABC-5012";
    let plan = record("plan-ABC-5012-payouts", Kind::Plan, "ABC-5012", "", folder);
    let row = Page::of_record(&plan, true, &settings());
    assert_eq!(
        (
            row["repo"].as_str(),
            row["pr"].as_u64(),
            row["key"].as_str()
        ),
        (Some("payouts"), None, Some("ABC-5012")),
        "{row}"
    );
    assert_eq!(row["job"], "plan session");
    assert_eq!(row["can"]["term"], true, "{row}");
    assert_eq!(row["can"]["export"], true, "{row}");
    let ended = Page::of_record(&plan, false, &settings());
    assert_eq!(ended["can"]["term"], false, "an ended one opens no window");
    assert_eq!(ended["can"]["export"], true, "{ended}");
}

#[test]
fn a_build_row_takes_its_repo_from_the_folder_when_its_id_lacks_it() {
    let folder = "/h/.pr-watch/checkouts/tickets/payouts-ABC-5011";
    let build = record("plan-ABC-5011", Kind::Build, "ABC-5011", "", folder);
    assert_eq!(
        Page::of_record(&build, true, &settings())["repo"],
        "payouts"
    );
    let part = record(
        "build-ABC-5011-orders",
        Kind::Build,
        "ABC-5011@orders",
        "",
        folder,
    );
    assert_eq!(
        Page::of_record(&part, true, &settings())["repo"],
        "orders",
        "a part names its repo"
    );
}

#[test]
fn a_row_with_no_repo_to_find_stays_without_one_and_a_chat_gets_no_links() {
    let plan = record("plan-API-4849", Kind::Plan, "API-4849", "", "");
    let row = Page::of_record(&plan, true, &settings());
    assert_eq!(
        (&row["repo"], row["can"]["term"].as_bool()),
        (&Value::Null, Some(true))
    );
    let chat = record("chat-1", Kind::Chat, "", "", "");
    let row = Page::of_record(&chat, true, &settings());
    assert_eq!(
        (row["can"]["term"].as_bool(), row["can"]["export"].as_bool()),
        (Some(false), Some(false))
    );
}
