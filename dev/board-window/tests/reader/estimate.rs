use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::estimate::Estimate;
use prw_dev::reader::itemcosts::{Costs, ItemCost};
use prw_dev::reader::sources::{Pool, Step, Way};

fn built(source: Step, size: &str, kind: &str, model: &str, effort: &str, units: f64) -> Built {
    Built {
        source,
        size: size.into(),
        kind: kind.into(),
        model: model.into(),
        effort: effort.into(),
        units,
        ..Built::default()
    }
}

fn shipped_item(source: Step, size: &str, kind: &str, shipped: &str, real_units: f64) -> ItemCost {
    ItemCost {
        source: source.word().into(),
        size: size.into(),
        kind: kind.into(),
        shipped: shipped.into(),
        real_units: Some(real_units),
        ..ItemCost::default()
    }
}

#[test]
fn expected_uses_exact_then_size_then_ratio_and_ignores_other_sources() {
    let builds = vec![
        built(Step::Api, "M", "bug", "sonnet", "high", 99.0),
        built(Step::Subscription, "M", "bug", "sonnet", "medium", 4.0),
        built(Step::Subscription, "M", "feature", "sonnet", "high", 6.0),
        built(Step::Subscription, "L", "bug", "opus", "high", 10.0),
    ];

    let cases = [
        ("exact", "M", "bug", ("sonnet", "medium"), Some(4.0)),
        (
            "same model & effort, size only",
            "M",
            "refactor",
            ("sonnet", "high"),
            Some(6.0),
        ),
        (
            "same model only, exact size+kind",
            "M",
            "feature",
            ("sonnet", "low"),
            Some(6.0),
        ),
        (
            "ratio fallback from opus (20) to sonnet (10)",
            "L",
            "bug",
            ("sonnet", "low"),
            Some(5.0),
        ),
        (
            "any size same model fallback",
            "XL",
            "bug",
            ("sonnet", "low"),
            Some(5.0),
        ),
        ("empty builds", "S", "bug", ("sonnet", "low"), None),
    ];

    for (name, size, kind, by, want) in cases {
        let src = if name == "empty builds" {
            Step::Agy(Pool::Gemini, Way::Subscription)
        } else {
            Step::Subscription
        };
        let got = Estimate::expected(&builds, src, size, kind, by);
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn minutes_of_prefers_size_and_kind_then_size_only() {
    let mut b1 = built(Step::Subscription, "M", "bug", "", "", 1.0);
    b1.minutes = Some(12.4);
    let mut b2 = built(Step::Subscription, "M", "feature", "", "", 1.0);
    b2.minutes = Some(20.0);
    let builds = vec![b1, b2];

    assert_eq!(Estimate::minutes_of(&builds, "M", "bug"), Some(12.0));
    assert_eq!(Estimate::minutes_of(&builds, "M", "refactor"), Some(16.0));
    assert_eq!(Estimate::minutes_of(&builds, "L", "bug"), None);
}

#[test]
fn item_estimates_and_error_pct_cover_units_usd_and_quota() {
    let mut rec = Costs::new();
    rec.insert(
        "i1".into(),
        shipped_item(Step::Subscription, "L", "bug", "2026-12-01T00:00:00Z", 8.0),
    );
    let mut api_item = shipped_item(Step::Api, "M", "bug", "2026-12-02T00:00:00Z", 1.0);
    api_item.real_usd = Some(1.25);
    rec.insert("i2".into(), api_item);
    let agy = Step::Agy(Pool::Claude, Way::Subscription);
    let mut agy_item = shipped_item(agy, "S", "bug", "2026-12-03T00:00:00Z", 2.0);
    agy_item.real_quota_pct = Some(3.4);
    rec.insert("i3".into(), agy_item);

    let built_sub = vec![built(Step::Subscription, "L", "bug", "opus", "high", 12.0)];
    assert_eq!(
        Estimate::item_units(
            &rec,
            &built_sub,
            Step::Subscription,
            "L",
            "bug",
            ("opus", "high")
        ),
        Some(8.0)
    );
    assert_eq!(
        Estimate::item_usd(&rec, &[], Step::Api, "M", "bug", ("", "")),
        Some(1.25)
    );
    assert_eq!(
        Estimate::item_quota_pct(&rec, &[], agy, "S", "bug", ("", "")),
        Some(3.4)
    );
    assert_eq!(Estimate::error_pct(Some(10.0), Some(12.5)), Some(25.0));
    assert_eq!(Estimate::error_pct(Some(0.0), Some(12.5)), None);
    assert_eq!(Estimate::error_pct(Some(10.0), None), None);
}
