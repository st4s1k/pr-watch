// The flags after `prw-dev run session`'s four words (cmd.rs lists them).
use super::flags::Flags;

/// What the flags after the four words say
#[derive(Default)]
pub struct Asked {
    pub size: String,
    pub retry: bool,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub plans: Vec<String>,
    pub before: Vec<String>,
    pub ends: String,
    pub over: String,
    pub item: String,
    pub no_wait: bool,
    pub flags: Flags,
}

impl Asked {
    /// The file names in one word, a space between them
    fn names(word: &str) -> Vec<String> {
        word.split(' ')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect()
    }

    /// The flags read; none when one is unknown or lacks its value
    pub fn of(words: &[String]) -> Option<Asked> {
        let mut a = Asked::default();
        let mut rest = words.iter();
        while let Some(flag) = rest.next() {
            match flag.as_str() {
                "--retry" => a.retry = true,
                "--no-wait" => a.no_wait = true,
                _ => {
                    let value = rest.next()?.clone();
                    match flag.as_str() {
                        "--size" => a.size = value,
                        "--model" => a.model = Some(value),
                        "--effort" => a.effort = Some(value),
                        "--plans" => a.plans = Self::names(&value),
                        "--before" => a.before = Self::names(&value),
                        "--ends" => a.ends = value,
                        "--over" => a.over = value,
                        "--item" => a.item = value,
                        "--started" => a.flags.started = value,
                        "--tag" => a.flags.tag = Some(value),
                        "--pauses" => a.flags.pauses = Some(value),
                        _ => return None,
                    }
                }
            }
        }
        Some(a)
    }
}
