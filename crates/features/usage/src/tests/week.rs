use super::*;

fn pass(kind: &str, began: i64) -> Pass {
    Pass {
        kind: kind.into(),
        claude: String::new(),
        cli: Cli::Claude,
        folder: String::new(),
        began,
        live: false,
        ended: None,
    }
}

#[test]
fn a_week_counts_the_passes_begun_in_it_by_kind_with_no_log_not_kept() {
    let now = 30 * 86_400;
    let passes = [
        pass("fix", now - 3600),
        pass("review", now - 7200),
        pass("review", now - 8 * 86_400),
        pass("review", now - 60),
    ];
    let lines = Group::lines(&passes, now, &[Cli::Claude]);
    let kinds: Vec<(&str, u64)> = lines
        .iter()
        .map(|line| {
            (
                line["kind"].as_str().unwrap(),
                line["passes"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(kinds, [("review", 2), ("fix", 1)]);
    assert_eq!(lines[0]["model"], NOT_KEPT);
    assert_eq!(
        (lines[0]["units"].clone(), lines[0]["share"].clone()),
        (Value::Null, Value::Null)
    );
}

#[test]
fn a_week_line_carries_its_facts_without_the_nulls() {
    assert_eq!(
        UsageWords::week_facts(3, Some(1_500_000), Some(21)),
        "3 passes · 1.5 M units a pass · 21 % of the use"
    );
    assert_eq!(UsageWords::week_facts(1, None, None), "1 pass");
    assert_eq!(
        UsageWords::week_facts(2, None, Some(40)),
        "2 passes · 40 % of the use"
    );
    let now = 30 * 86_400;
    let lines = Group::lines(&[pass("review", now - 60)], now, &[Cli::Claude]);
    assert_eq!(lines[0]["facts"], "1 pass");
    assert_eq!(lines[0]["cli"], "claude");
}

#[test]
fn antigravity_passes_group_separately_from_claude_passes() {
    let now = 30 * 86_400;
    let claude = pass("review", now - 60);
    let agy = Pass {
        cli: Cli::Agy,
        ..pass("review", now - 60)
    };
    let lines = Group::lines(&[agy, claude], now, &[Cli::Claude, Cli::Agy]);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["cli"], "claude");
    assert_eq!(lines[1]["cli"], "agy");
}

#[test]
fn group_lines_filters_to_allowed_clis() {
    let now = 30 * 86_400;
    let claude = pass("review", now - 60);
    let agy = Pass {
        cli: Cli::Agy,
        ..pass("review", now - 60)
    };
    let lines = Group::lines(&[agy, claude], now, &[Cli::Agy]);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["cli"], "agy");
}

#[test]
fn week_lines_populate_aligned_cells_without_changing_facts() {
    let now = 30 * 86_400;
    let lines = Group::lines(&[pass("review", now - 60)], now, &[Cli::Claude]);
    assert_eq!(lines[0]["facts"], "1 pass");
    assert_eq!(lines[0]["cells"], serde_json::json!(["1 pass", "", ""]));
}
