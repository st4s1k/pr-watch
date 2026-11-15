use super::*;

const AT: &str = "2026-11-02T10:00:00Z";

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".into(),
        name: "orders".into(),
        host: String::new(),
        me: String::new(),
        folder: String::new(),
    }
}

fn red() -> Value {
    json!({"state": "red", "error": null, "redSince": "2026-11-02T09:22:00Z",
            "failing": [{"name": "build", "url": "https://x/1", "at": "2026-11-02T09:22:00Z"}]})
}

fn state(name: &str) -> Value {
    json!({"state": name, "error": null, "failing": [], "redSince": null})
}

#[test]
fn only_a_settled_change_is_a_turn() {
    let settled = |s: &str| json!({"settled": s, "redSince": "2026-11-02T09:22:00Z"});
    let told = |ci: &Value, before: Option<&Value>| {
        Turn::at(&repo(), AT).of(ci, before).0.map(|n| n.subtitle)
    };
    // The first sight tells nothing, red or green.
    assert!(told(&red(), None).is_none() && told(&state("green"), None).is_none());
    // Green to red and red to green are told; the same again is not.
    assert_eq!(
        told(&red(), Some(&settled("green"))).as_deref(),
        Some("orders: main went red")
    );
    assert_eq!(
        told(&state("green"), Some(&settled("red"))).as_deref(),
        Some("orders: main is green again")
    );
    assert!(told(&red(), Some(&settled("red"))).is_none());
    assert!(told(&state("green"), Some(&settled("green"))).is_none());
    // Running, no checks and a failed read keep what was settled.
    let failed = json!({"state": "green", "error": "HTTP 502"});
    for ci in [state("running"), state("none"), state("unknown"), failed] {
        let (notice, kept) = Turn::at(&repo(), AT).of(&ci, Some(&settled("red")));
        assert!(notice.is_none() && kept["settled"] == "red", "{ci}");
    }
}

#[test]
fn red_since_is_kept_until_green() {
    let (_, kept) = Turn::at(&repo(), AT).of(
        &state("green"),
        Some(&json!({"settled": "red", "redSince": "x"})),
    );
    assert!(kept["redSince"].is_null());
    let mut without = red();
    without["redSince"] = Value::Null;
    let (_, kept) = Turn::at(&repo(), AT).of(
        &without,
        Some(&json!({"settled": "red", "redSince": "2026-11-02T08:00:00Z"})),
    );
    assert_eq!(kept["redSince"], "2026-11-02T08:00:00Z");
    let (_, kept) = Turn::at(&repo(), AT).of(&without, None);
    assert_eq!(kept["redSince"], AT);
}

#[test]
fn the_words_say_the_check_and_how_long() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let red = Turn::at(&repo(), AT).went_red(&red());
    assert_eq!(red.message, "build failed on main at 09:22");
    assert_eq!(red.url, "https://x/1");
    let green = Turn::at(&repo(), AT).green_again(Some("2026-11-02T09:22:00Z"));
    assert_eq!(green.message, "red for 38 min");
    assert_eq!(green.url, "https://github.com/acme/orders/commits/main");
    assert_eq!(
        Turn::at(&repo(), AT).green_again(None).message,
        "its checks passed"
    );
    assert_eq!(told("yesterday 23:50"), "yesterday 23:50");
    assert_eq!(told("Sat 14:41"), "on Sat 14:41");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
