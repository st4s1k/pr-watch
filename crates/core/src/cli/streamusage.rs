use serde_json::Value;

const MODEL_KEYS: [&str; 4] = [
    "inputTokens",
    "outputTokens",
    "cacheReadInputTokens",
    "cacheCreationInputTokens",
];
const USAGE_KEYS: [&str; 4] = [
    "input_tokens",
    "output_tokens",
    "cache_read_input_tokens",
    "cache_creation_input_tokens",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamUsage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl StreamUsage {
    pub(crate) fn claude(models: Option<&Value>, usage: Option<&Value>) -> Option<Self> {
        let models = models.and_then(Value::as_object);
        if let Some(models) = models.filter(|models| !models.is_empty()) {
            let each = models.values().map(|model| Self::read(model, MODEL_KEYS));
            return Some(each.fold(Self::default(), Self::plus));
        }
        usage
            .filter(|usage| usage.is_object())
            .map(|usage| Self::read(usage, USAGE_KEYS))
    }

    pub(crate) fn agy(usage: Option<&Value>) -> Option<Self> {
        let usage = usage.filter(|usage| usage.is_object())?;
        let read = Self::read(
            usage,
            ["input_tokens", "output_tokens", "cache_read_tokens", ""],
        );
        Some(Self {
            output: read.output + Self::count(usage, "thinking_tokens"),
            ..read
        })
    }

    fn count(from: &Value, key: &str) -> u64 {
        from.get(key).and_then(Value::as_u64).unwrap_or(0)
    }

    fn read(from: &Value, [input, output, cache_read, cache_write]: [&str; 4]) -> Self {
        Self {
            input: Self::count(from, input),
            output: Self::count(from, output),
            cache_read: Self::count(from, cache_read),
            cache_write: Self::count(from, cache_write),
        }
    }

    fn plus(self, other: Self) -> Self {
        Self {
            input: self.input + other.input,
            output: self.output + other.output,
            cache_read: self.cache_read + other.cache_read,
            cache_write: self.cache_write + other.cache_write,
        }
    }

    pub fn total(self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write
    }
}
