use num_traits::ToPrimitive;
use regex::Regex;
use serde_json::{json, Map, Value};

use super::Dynamic;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Function {
    Required,
    Regex,
    Length,
    Numeric,
    Email,
    FormatString,
    FormatNumber,
    Pluralize,
    OpenUrl,
    And,
    Or,
    Not,
}

impl Function {
    const MOST_DECIMALS: usize = 20;

    pub(crate) fn of(name: &str) -> Option<Function> {
        Some(match name {
            "required" => Function::Required,
            "regex" => Function::Regex,
            "length" => Function::Length,
            "numeric" => Function::Numeric,
            "email" => Function::Email,
            "formatString" => Function::FormatString,
            "formatNumber" => Function::FormatNumber,
            "pluralize" => Function::Pluralize,
            "openUrl" => Function::OpenUrl,
            "and" => Function::And,
            "or" => Function::Or,
            "not" => Function::Not,
            _ => return None,
        })
    }

    pub(crate) fn run(self, d: &Dynamic<'_>, args: &Value) -> Value {
        let value = &args["value"];
        match self {
            Function::Required => json!(!Self::empty(&d.value(value))),
            Function::Regex => {
                let pattern = args["pattern"].as_str().unwrap_or_default();
                json!(Regex::new(pattern).is_ok_and(|found| found.is_match(&d.string(value))))
            }
            Function::Length => {
                let count = u64::try_from(d.string(value).chars().count()).unwrap_or(u64::MAX);
                let low = args["min"].as_u64().is_none_or(|min| count >= min);
                let high = args["max"].as_u64().is_none_or(|max| count <= max);
                json!(low && high)
            }
            Function::Numeric => {
                let number = d.number(value);
                let low = args["min"].as_f64().is_none_or(|min| number >= min);
                let high = args["max"].as_f64().is_none_or(|max| number <= max);
                json!(low && high)
            }
            Function::Email => json!(Self::email(&d.string(value))),
            Function::FormatString => json!(Self::interpolate(d, &d.string(value))),
            Function::FormatNumber => {
                let decimals = d
                    .number(&args["decimals"])
                    .to_usize()
                    .unwrap_or_default()
                    .min(Self::MOST_DECIMALS);
                let grouping = args.get("grouping").is_none_or(|on| d.flag(on));
                json!(Self::formatted(d.number(value), decimals, grouping))
            }
            Function::Pluralize => {
                let form = if (d.number(value) - 1.0).abs() < f64::EPSILON {
                    "one"
                } else {
                    "other"
                };
                json!(d.string(&args[form]))
            }
            Function::OpenUrl => Value::Null,
            Function::And => json!(Self::flags(d, args).iter().all(|on| *on)),
            Function::Or => json!(Self::flags(d, args).iter().any(|on| *on)),
            Function::Not => json!(!d.flag(value)),
        }
    }

    fn empty(value: &Value) -> bool {
        match value {
            Value::Null => true,
            Value::String(text) => text.is_empty(),
            Value::Array(items) => items.is_empty(),
            Value::Object(named) => named.is_empty(),
            Value::Bool(_) | Value::Number(_) => false,
        }
    }

    fn flags(d: &Dynamic<'_>, args: &Value) -> Vec<bool> {
        args["values"]
            .as_array()
            .map(|values| values.iter().map(|one| d.flag(one)).collect())
            .unwrap_or_default()
    }

    fn email(text: &str) -> bool {
        let mut parts = text.split('@');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(name), Some(host), None) => {
                !name.is_empty()
                    && host.contains('.')
                    && !host.starts_with('.')
                    && !host.ends_with('.')
            }
            _ => false,
        }
    }

    fn formatted(number: f64, decimals: usize, grouping: bool) -> String {
        let plain = format!("{number:.decimals$}");
        if !grouping {
            return plain;
        }
        let (sign, digits) = plain
            .strip_prefix('-')
            .map_or(("", plain.as_str()), |rest| ("-", rest));
        let (whole, fraction) = digits
            .split_once('.')
            .map_or((digits, None), |(whole, fraction)| (whole, Some(fraction)));
        let mut grouped = String::new();
        for (at, digit) in whole.chars().enumerate() {
            if at > 0 && (whole.len() - at) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(digit);
        }
        match fraction {
            Some(fraction) => format!("{sign}{grouped}.{fraction}"),
            None => format!("{sign}{grouped}"),
        }
    }

    fn interpolate(d: &Dynamic<'_>, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("${") {
            if rest[..at].ends_with('\\') {
                out.push_str(&rest[..at - 1]);
                out.push_str("${");
                rest = &rest[at + 2..];
                continue;
            }
            out.push_str(&rest[..at]);
            let inner = &rest[at + 2..];
            let Some(end) = Self::closing(inner) else {
                out.push_str(&rest[at..]);
                return out;
            };
            let expression = &inner[..end];
            match Self::expression(d, expression) {
                Some(value) => out.push_str(&Dynamic::text_of(&value)),
                None => out.push_str(&rest[at..=at + 2 + end]),
            }
            rest = &inner[end + 1..];
        }
        out.push_str(rest);
        out
    }

    fn closing(text: &str) -> Option<usize> {
        let mut depth = 0usize;
        let mut quote = None;
        let mut previous = ' ';
        for (at, c) in text.char_indices() {
            if let Some(open) = quote {
                if c == open {
                    quote = None;
                }
            } else {
                match c {
                    '\'' | '"' => quote = Some(c),
                    '{' if previous == '$' => depth += 1,
                    '}' if depth == 0 => return Some(at),
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            previous = c;
        }
        None
    }

    fn expression(d: &Dynamic<'_>, expression: &str) -> Option<Value> {
        let expression = expression.trim();
        if let Some((name, args)) = expression
            .strip_suffix(')')
            .and_then(|call| call.split_once('('))
        {
            let function = Function::of(name.trim())?;
            let args = Self::named(d, args)?;
            return Some(function.run(d, &args));
        }
        let path = !expression.is_empty()
            && expression
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '/' | '_' | '-' | '.' | '~'));
        path.then(|| d.value(&json!({"@path": expression})))
    }

    fn named(d: &Dynamic<'_>, text: &str) -> Option<Value> {
        let mut args = Map::new();
        for part in Self::split(text) {
            if part.trim().is_empty() {
                continue;
            }
            let (key, value) = part.split_once(':')?;
            args.insert(key.trim().to_owned(), Self::argument(d, value.trim())?);
        }
        Some(Value::Object(args))
    }

    fn split(text: &str) -> Vec<&str> {
        let mut parts = Vec::new();
        let mut depth = 0usize;
        let mut quote = None;
        let mut start = 0;
        for (at, c) in text.char_indices() {
            if let Some(open) = quote {
                if c == open {
                    quote = None;
                }
                continue;
            }
            match c {
                '\'' | '"' => quote = Some(c),
                '{' | '(' => depth += 1,
                '}' | ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(&text[start..at]);
                    start = at + 1;
                }
                _ => {}
            }
        }
        parts.push(&text[start..]);
        parts
    }

    fn argument(d: &Dynamic<'_>, text: &str) -> Option<Value> {
        for quote in ['\'', '"'] {
            if let Some(inner) = text
                .strip_prefix(quote)
                .and_then(|rest| rest.strip_suffix(quote))
            {
                return Some(json!(inner));
            }
        }
        match text {
            "true" => return Some(json!(true)),
            "false" => return Some(json!(false)),
            _ => {}
        }
        if let Ok(number) = text.parse::<f64>() {
            return Some(json!(number));
        }
        let inner = text.strip_prefix("${")?.strip_suffix('}')?;
        Self::expression(d, inner)
    }
}
