use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::done::{self, DoneRow, LaneDone};
use prw_dev::reader::estimate::CostUnit;
use prw_dev::reader::itemcosts::Costs;
use prw_dev::reader::queue::Prices;
use prw_dev::reader::sources::Step;

fn row(sha: &str, title: &str) -> DoneRow {
    DoneRow {
        day: "12-03 10:00".into(),
        title: title.into(),
        sha: sha.into(),
        ..DoneRow::default()
    }
}

fn ready(rest: &str) -> String {
    format!("2026-12-03 09:00:00 build session: READY {rest}")
}

fn priced(rows: Vec<DoneRow>, built: &[Built], log: &[String]) -> Vec<DoneRow> {
    let items = Costs::new();
    let prices = Prices {
        built,
        items: &items,
        usual: &[],
        unit: Some(10.0),
        tools_ran: None,
        tools_spent: None,
        settings: None,
        log,
    };
    let mut lanes: Vec<(&'static str, LaneDone)> = vec![("queue", Ok(rows))];
    done::price(&mut lanes, &prices, crate::common::at("2026-12-03 12:00"));
    lanes.remove(0).1.unwrap()
}

#[test]
fn each_log_line_is_parsed_once_however_many_done_rows_there_are() {
    let rows: Vec<DoneRow> = (0..5)
        .map(|i| row(&format!("{i}{i}{i}aaaa"), &format!("Item {i}")))
        .collect();
    let mut log: Vec<String> = (0..8)
        .map(|i| ready(&format!("{i}{i}{i}aaaa Item {i} · $0.5{i} · opus · high")))
        .collect();
    log.extend((0..4).map(|i| format!("2026-12-03 09:0{i}:00 runner: idle")));
    let before = done::log_lines_parsed();
    let rows = priced(rows, &[], &log);
    assert_eq!(
        done::log_lines_parsed() - before,
        log.len(),
        "12 log lines, 5 done rows: each line parsed once"
    );
    assert_eq!(rows[3].cost.as_ref().and_then(|c| c.value), Some(0.53));
}

#[test]
fn a_done_row_is_priced_from_every_built_row_and_log_line_that_names_it() {
    let built = [
        Built {
            units: 2.0,
            ready: "abc1234def Alpha item".into(),
            model: "sonnet".into(),
            effort: "low".into(),
            source: Step::Subscription,
            ..Built::default()
        },
        Built {
            units: 5.0,
            ready: "fff0000 Someone else".into(),
            model: "haiku".into(),
            effort: "low".into(),
            source: Step::Subscription,
            ..Built::default()
        },
        Built {
            units: 1.0,
            ready: "abc12 ".into(),
            model: "opus".into(),
            effort: "max".into(),
            source: Step::Subscription,
            ..Built::default()
        },
    ];
    let log = [
        ready("bcd23 · $0.50 · opus · high"),
        "2026-12-03 09:01:00 runner: idle".to_string(),
        ready("zzz9999 Beta  item · $0.25 · haiku · medium"),
        ready("bcd9999 Not beta · $9.00 · opus · max"),
        ready("eee1111 Epsilon · Antigravity 2.5M tokens · gemini-pro · high"),
        ready("eee1 · Antigravity 500k tokens"),
    ];
    let rows = priced(
        vec![
            row("abc1234", "Alpha item"),
            row("bcd2345", "Beta item."),
            row("cde3456", "Gamma"),
            row("eee1111", "Epsilon"),
            row("", "Someone"),
        ],
        &built,
        &log,
    );

    let alpha = &rows[0];
    assert_eq!(alpha.cost_hover.as_deref(), Some("3.00 M units"));
    assert_eq!(
        alpha.cost.as_ref().map(|c| c.unit),
        Some(CostUnit::ClaudeWeekPct)
    );
    assert_eq!(alpha.model.as_deref(), Some("opus"));
    assert_eq!(alpha.effort.as_deref(), Some("max"));
    assert!(!alpha.cost_is_estimate);

    let beta = &rows[1];
    assert_eq!(beta.cost.as_ref().map(|c| c.unit), Some(CostUnit::Dollars));
    assert_eq!(beta.cost.as_ref().and_then(|c| c.value), Some(0.75));
    assert_eq!(beta.model.as_deref(), Some("haiku"));
    assert_eq!(beta.effort.as_deref(), Some("medium"));

    let gamma = &rows[2];
    assert_eq!(gamma.cost, None);
    assert_eq!(gamma.model, None);
    assert_eq!(gamma.unknown_why.as_deref(), Some("No size on this item."));

    let epsilon = &rows[3];
    assert_eq!(
        epsilon.cost.as_ref().map(|c| c.unit),
        Some(CostUnit::Tokens)
    );
    assert_eq!(epsilon.cost.as_ref().and_then(|c| c.value), Some(3.0));
    assert_eq!(epsilon.model.as_deref(), Some("gemini-pro"));
    assert_eq!(epsilon.effort.as_deref(), Some("high"));

    let no_sha = &rows[4];
    assert_eq!(
        no_sha.cost, None,
        "an empty sha matches no ready line by sha"
    );
}
