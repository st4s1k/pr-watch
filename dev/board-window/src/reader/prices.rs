use prw_core::cli::logtokens::LogTokens;

pub struct Prices;

struct UsdPrice {
    alias: &'static str,
    input: f64,
    cache_read: f64,
    output: f64,
}

impl Prices {
    const PRICES: [(&'static str, f64); 10] = [
        ("fable", 40.0),
        ("opus", 20.0),
        ("sonnet", 10.0),
        ("haiku", 0.5),
        ("argon", 30.0),
        ("neon", 15.0),
        ("carbon", 15.0),
        ("orchestrator", 15.0),
        ("flash", 3.0),
        ("hydrogen", 3.0),
    ];

    const USD_PRICES: [UsdPrice; 10] = [
        UsdPrice {
            alias: "fable",
            input: 10.0,
            cache_read: 1.0,
            output: 50.0,
        },
        UsdPrice {
            alias: "opus",
            input: 5.0,
            cache_read: 0.5,
            output: 25.0,
        },
        UsdPrice {
            alias: "sonnet",
            input: 3.0,
            cache_read: 0.3,
            output: 15.0,
        },
        UsdPrice {
            alias: "haiku",
            input: 1.0,
            cache_read: 0.1,
            output: 5.0,
        },
        UsdPrice {
            alias: "argon",
            input: 5.0,
            cache_read: 0.5,
            output: 30.0,
        },
        UsdPrice {
            alias: "neon",
            input: 2.5,
            cache_read: 0.25,
            output: 15.0,
        },
        UsdPrice {
            alias: "carbon",
            input: 2.5,
            cache_read: 0.25,
            output: 15.0,
        },
        UsdPrice {
            alias: "orchestrator",
            input: 2.5,
            cache_read: 0.25,
            output: 15.0,
        },
        UsdPrice {
            alias: "flash",
            input: 0.5,
            cache_read: 0.05,
            output: 3.0,
        },
        UsdPrice {
            alias: "hydrogen",
            input: 0.5,
            cache_read: 0.05,
            output: 3.0,
        },
    ];

    pub fn usd_of(model: &str, input: f64, cache_read: f64, output: f64) -> Option<f64> {
        let lower = model.to_ascii_lowercase();
        let p = Self::USD_PRICES.iter().find(|p| lower.contains(p.alias))?;
        Some((input * p.input + cache_read * p.cache_read + output * p.output) / 1e6)
    }

    pub fn usd_of_tokens(t: &LogTokens) -> Option<f64> {
        let written_1h = t.cache_creation_1h;
        let written_5m = (t.cache_creation - written_1h).max(0.0);
        let input = t.input + 1.25 * written_5m + 2.0 * written_1h;
        Self::usd_of(&t.model, input, t.cache_read, t.output)
    }

    pub fn ratio(item: &str, other: &str) -> f64 {
        let price = |model: &str| {
            Self::PRICES
                .iter()
                .find(|(alias, _)| model.contains(alias))
                .map(|(_, price)| *price)
        };
        price(item)
            .zip(price(other))
            .map_or(1.0, |(item, other)| item / other)
    }

    pub(crate) fn round(x: f64, digits: i32) -> f64 {
        let p = 10f64.powi(digits);
        (x * p).round_ties_even() / p
    }

    pub(crate) fn window_pct(cost: f64, unit: f64) -> f64 {
        Self::round(cost / unit, 1)
    }
}
