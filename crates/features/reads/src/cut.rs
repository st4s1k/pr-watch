//! Passwords and tokens cut from what a read gives: a field whose name says it holds one is blanked, and so is a token in
//! a link (`?t=<token>`).
use serde_json::Value;

const CUT: &str = "[cut]";
const NAMES: [&str; 6] = [
    "token",
    "password",
    "passwd",
    "secret",
    "credential",
    "apikey",
];

/// A text a read gave, before its secrets are cut.
pub struct Cut<'a>(pub &'a str);

impl Cut<'_> {
    fn secret_name(name: &str) -> bool {
        let low = name.to_lowercase().replace(['_', '-'], "");
        NAMES.iter().any(|word| low.contains(word))
    }

    /// A link's `t=<token>` (or `token=`) blanked.
    fn link(text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['?', '&']) {
            out.push_str(&rest[..=at]);
            rest = &rest[at + 1..];
            for name in ["t=", "token="] {
                if let Some(after) = rest.strip_prefix(name) {
                    let end = after
                        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
                        .unwrap_or(after.len());
                    out.push_str(name);
                    out.push_str(CUT);
                    rest = &after[end..];
                    break;
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// `value` with every secret field blanked and every link's token cut, however deep.
    pub fn value(value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(name, one)| {
                        let kept = if Self::secret_name(name)
                            && !one.is_null()
                            && one != &Value::Bool(false)
                            && one != &Value::Bool(true)
                        {
                            Value::String(CUT.into())
                        } else {
                            Self::value(one)
                        };
                        (name.clone(), kept)
                    })
                    .collect(),
            ),
            Value::Array(list) => Value::Array(list.iter().map(Self::value).collect()),
            Value::String(text) => Value::String(Self::link(text)),
            other => other.clone(),
        }
    }

    /// An answer's body with its secrets cut: JSON is cut by field, anything else line by line for the links.
    pub fn body(&self) -> String {
        let text = self.0;
        match serde_json::from_str::<Value>(text) {
            Ok(json) => serde_json::to_string_pretty(&Self::value(&json))
                .unwrap_or_else(|_| Self::link(text)),
            Err(_) => Self::link(text),
        }
    }
}
