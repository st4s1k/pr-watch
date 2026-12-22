use super::{hours_began, hours_of, Repo};
use serde_json::json;

#[test]
fn gh_takes_the_enterprise_host_before_the_name_but_not_github_com() {
    assert_eq!(
        Repo::at("ghe.acme.test", "acme/orders".parse().unwrap()).gh_arg(),
        "ghe.acme.test/acme/orders"
    );
    assert_eq!(
        Repo::at("github.com", "acme/orders".parse().unwrap()).gh_arg(),
        "acme/orders"
    );
}

#[test]
fn a_file_links_to_its_line_at_the_head_read_with_the_path_encoded() {
    let repo = Repo::at("ghe.acme.test", "acme/orders".parse().unwrap());
    assert_eq!(
        repo.blob_url("abc1234def", "src/a b/c#1.rs", Some(25)),
        "https://ghe.acme.test/acme/orders/blob/abc1234def/src/a%20b/c%231.rs#L25"
    );
    assert_eq!(
        repo.blob_url("abc1234def", "src/main.rs", None),
        "https://ghe.acme.test/acme/orders/blob/abc1234def/src/main.rs",
        "no line, no #L"
    );
    assert_eq!(
        Repo::at("", "acme/orders".parse().unwrap()).blob_url("h", "é.rs", Some(1)),
        "https://github.com/acme/orders/blob/h/%C3%A9.rs#L1"
    );
}

#[test]
fn a_repo_at_a_host_is_named_by_its_short_name_with_no_login_and_no_folder() {
    let repo = Repo::at("", "acme/orders".parse().unwrap());
    assert_eq!(repo.name.as_str(), "orders");
    assert_eq!(repo.repo.as_str(), "acme/orders");
    assert_eq!(repo.host, "");
    assert!(repo.me.is_none());
    assert_eq!(repo.folder, "");
    assert_eq!(
        Repo::at("github.com", "acme/orders".parse().unwrap()).host,
        "github.com"
    );
}

#[test]
fn an_unwatched_repo_is_named_with_its_owner_so_it_never_meets_a_watched_one() {
    let repo = Repo::unwatched("github.com", "acme/money-lib".parse().unwrap());
    assert_eq!(repo.name.as_str(), "acme__money-lib");
    assert_eq!(repo.repo.as_str(), "acme/money-lib");
    assert!(repo.me.is_none() && repo.folder.is_empty());
}

#[test]
fn hours_switched_on_without_a_right_time_keep_eight_to_seven() {
    assert_eq!(hours_of(&json!({"on": true})), Some((480, 1140)));
    assert_eq!(
        hours_of(&json!({"on": true, "from": "9", "to": "19:00"})),
        Some((480, 1140))
    );
    assert_eq!(
        hours_of(&json!({"on": true, "from": "25:00", "to": "19:00"})),
        Some((480, 1140))
    );
    assert_eq!(hours_of(&json!({"to": "19:00"})), Some((480, 1140)));
}

#[test]
fn hours_switched_off_or_never_set_mean_always_working_and_right_times_stay() {
    assert_eq!(
        hours_of(&json!({"on": false, "from": "08:00", "to": "19:00"})),
        None
    );
    assert_eq!(hours_of(&json!({})), None);
    assert_eq!(hours_of(&json!(null)), None);
    assert_eq!(
        hours_of(&json!({"on": true, "from": "22:00", "to": "06:00"})),
        Some((1320, 360))
    );
    assert_eq!(
        hours_of(&json!({"from": "9:05", "to": "19:00"})),
        Some((545, 1140))
    );
}

#[test]
fn the_working_hours_that_run_now_began_at_their_start_also_the_day_before() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let at = |text: &str| crate::clock::parse(text).unwrap();
    let day = Some((9 * 60, 17 * 60));
    let night = Some((22 * 60, 6 * 60));
    let ten = "2026-11-03T10:00:30Z";
    for (hours, now, began) in [
        (day, "2026-11-03T09:00:00Z", Some("2026-11-03T09:00:00Z")),
        (day, ten, Some("2026-11-03T09:00:00Z")),
        (day, "2026-11-03T08:59:59Z", None),
        (day, "2026-11-03T17:00:00Z", None),
        (night, "2026-11-03T23:00:00Z", Some("2026-11-03T22:00:00Z")),
        (night, "2026-11-04T02:00:00Z", Some("2026-11-03T22:00:00Z")),
        (night, ten, None),
        (None, ten, None),
        (Some((9 * 60, 9 * 60)), ten, None),
    ] {
        assert_eq!(
            hours_began(hours, at(now)),
            began.map(at),
            "{hours:?} at {now}"
        );
    }
}
