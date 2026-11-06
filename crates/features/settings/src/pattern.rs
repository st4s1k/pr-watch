//! The patterns of Settings' fields: each as the JavaScript text the page checks as you type, and the function here
//! that says the same (no regex crate: they are small).

pub type Pattern = (&'static str, fn(&str) -> bool);

fn name_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn all(text: &str, fits: impl Fn(char) -> bool) -> bool {
    !text.is_empty() && text.chars().all(fits)
}

pub const HOST: Pattern = ("^[A-Za-z0-9.-]+(:[0-9]+)?$", host);
pub fn host(text: &str) -> bool {
    let (name, port) = text
        .split_once(':')
        .map_or((text, None), |(n, p)| (n, Some(p)));
    all(name, |c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && port.is_none_or(|p| all(p, |c| c.is_ascii_digit()))
}

pub const LABEL: Pattern = ("^[A-Za-z0-9][A-Za-z0-9._-]*$", |text| {
    text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && all(text, |c| c.is_ascii_alphanumeric() || "._-".contains(c))
});

pub const HHMM: Pattern = ("^([01]?[0-9]|2[0-3]):([0-5][0-9])$", |text| {
    hhmm(text).is_some()
});
/// "8:05" or "08:05" as "08:05"; None when it is not a time of day.
pub fn hhmm(text: &str) -> Option<String> {
    let (hour, minute) = text.trim().split_once(':')?;
    let digits = |part: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&part.len()) && part.chars().all(|c| c.is_ascii_digit())
    };
    (digits(hour, 1..=2)
        && digits(minute, 2..=2)
        && hour.parse::<u8>().ok()? < 24
        && minute.parse::<u8>().ok()? < 60)
        .then(|| format!("{:02}:{minute}", hour.parse::<u8>().unwrap_or(0)))
}

pub const HTTPS: Pattern = ("^https://[^/]", |text| {
    text.strip_prefix("https://")
        .is_some_and(|rest| !rest.starts_with('/') && !rest.is_empty())
});

pub const BRANCH: Pattern = ("^[A-Za-z0-9._/-]+$", |text| {
    all(text, |c| c.is_ascii_alphanumeric() || "._/-".contains(c))
});

pub const REPO: Pattern = ("^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$", |text| {
    text.split_once('/').is_some_and(|(owner, name)| {
        let part = |p: &str| all(p, |c| c.is_ascii_alphanumeric() || "_.-".contains(c));
        part(owner) && part(name)
    })
});

pub const NAME: Pattern = ("^[A-Za-z0-9_-]+$", |text| all(text, name_part));

pub const GROUP: Pattern = ("^[^\\s@,][^,]{0,59}$", |text| {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| !c.is_whitespace() && c != '@' && c != ',')
        && text.chars().count() <= 60
        && chars.all(|c| c != ',')
});

pub const LOGIN: Pattern = ("^[A-Za-z0-9][A-Za-z0-9_-]{0,62}(\\[bot\\])?$", |text| {
    let name = text.strip_suffix("[bot]").unwrap_or(text);
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.len() <= 63
        && all(name, name_part)
});

pub const ONE_OF_LEVEL: Pattern = ("^(full|comments|none)$", |text| {
    ["full", "comments", "none"].contains(&text)
});
pub const ONE_OF_METHOD: Pattern = ("^(squash|merge|rebase)$", |text| {
    ["squash", "merge", "rebase"].contains(&text)
});
pub const ONE_OF_BUSY: Pattern = ("^(ask|pause|add|wait)$", |text| {
    ["ask", "pause", "add", "wait"].contains(&text)
});
