use std::borrow::Cow;

pub(crate) struct RepoField<'a> {
    pub(crate) raw: &'a str,
}

impl<'a> RepoField<'a> {
    const KEY: &'static str = "\"repo\":";
    const CUT: char = '…';

    pub(crate) fn at(before: &str, rest: &'a str) -> Option<Self> {
        if !before.strip_suffix('"')?.ends_with(Self::KEY) {
            return None;
        }
        let line = rest.lines().next()?;
        let end = Self::closing_quote(line)
            .or_else(|| line.find(Self::CUT))
            .unwrap_or(line.len());
        (end > 0).then(|| Self { raw: &line[..end] })
    }

    fn closing_quote(line: &str) -> Option<usize> {
        let mut escaped = false;
        let end = line.bytes().position(|byte| {
            let closes = byte == b'"' && !escaped;
            escaped = byte == b'\\' && !escaped;
            closes
        })?;
        let after = &line[end + 1..];
        (after.is_empty() || after.starts_with([',', '}', Self::CUT])).then_some(end)
    }

    pub(crate) fn value(&self) -> Cow<'a, str> {
        if !self.raw.contains('\\') {
            return Cow::Borrowed(self.raw);
        }
        serde_json::from_str(&format!("\"{}\"", self.raw))
            .map_or(Cow::Borrowed(self.raw), Cow::Owned)
    }
}
