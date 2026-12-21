use prw_core::notifier::MockNotifier;
use prw_types::clock;
use serde_json::{json, Value};

use super::*;

const INSIDE: &str = "2026-11-02T10:00:00Z";
const OUTSIDE: &str = "2026-11-02T22:00:00Z";

fn teller<'a>(config: Value, at: &str, notifier: &'a MockNotifier) -> Teller<'a> {
    Teller::new(Settings::from(config), clock::parse(at).unwrap(), notifier)
}

fn comment() -> Event {
    Event {
        kind: "comment",
        key: "orders#167".into(),
        text: "orders #167: comment from dana".into(),
    }
}

fn main_went_red() -> Notice {
    Notice {
        subtitle: "orders: main went red".into(),
        message: "build failed on main".into(),
        ..Default::default()
    }
}

fn told_once(title: &'static str, notice: Notice) -> MockNotifier {
    let mut notifier = MockNotifier::new();
    notifier
        .expect_send()
        .withf(move |said, sent| said == title && *sent == notice)
        .times(1)
        .return_const(());
    notifier
}

fn untold() -> MockNotifier {
    MockNotifier::new()
}

#[test]
fn a_new_comment_is_told_once_with_its_card() {
    let notifier = told_once(
        "PR Watch",
        Notice {
            message: "orders #167: comment from dana".into(),
            card: "orders/167".into(),
            ..Default::default()
        },
    );
    teller(json!({}), INSIDE, &notifier).events(&[comment()]);
}

#[test]
fn nothing_is_told_outside_the_working_hours() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let notifier = untold();
    let hours = json!({"working_hours": {"on": true, "from": "08:00", "to": "19:00"}});
    let teller = teller(hours, OUTSIDE, &notifier);
    teller.events(&[comment()]);
    teller.main(&[main_went_red()]);
}

#[test]
fn a_kind_switched_off_is_not_told() {
    let notifier = untold();
    let off = json!({"notifications": {"comment": false}});
    teller(off, INSIDE, &notifier).events(&[comment()]);
}

#[test]
fn a_title_left_in_the_config_is_ignored() {
    let notifier = told_once("PR Watch", main_went_red());
    teller(json!({"title": "Work"}), INSIDE, &notifier).main(&[main_went_red()]);
}
