pub(crate) trait Needle {
    fn needle(&self) -> &str;
}

pub(crate) struct ByFirstByte<T> {
    groups: Vec<Vec<T>>,
}

impl<T: Needle> ByFirstByte<T> {
    pub(crate) fn of(items: Vec<T>) -> Self {
        let mut groups: Vec<Vec<T>> = (0..=u8::MAX).map(|_| Vec::new()).collect();
        for item in items {
            if let Some(first) = item.needle().bytes().next() {
                groups[usize::from(first.to_ascii_lowercase())].push(item);
            }
        }
        Self { groups }
    }

    pub(crate) fn starting<'items, 'text>(
        &'items self,
        text: &'text str,
    ) -> impl Iterator<Item = (&'items T, &'text str)> {
        text.bytes()
            .next()
            .into_iter()
            .flat_map(|first| &self.groups[usize::from(first.to_ascii_lowercase())])
            .filter_map(move |item| {
                Self::strip_prefix_ignore_ascii_case(text, item.needle()).map(|tail| (item, tail))
            })
    }

    fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
        let bytes = text.as_bytes();
        let len = needle.len();
        (bytes.len() >= len && bytes[..len].eq_ignore_ascii_case(needle.as_bytes()))
            .then(|| &text[len..])
    }

    pub(crate) fn whole(&self, text: &str) -> Option<&T> {
        self.starting(text)
            .find(|(_, tail)| tail.is_empty())
            .map(|(item, _)| item)
    }
}

#[cfg(test)]
#[path = "tests/firstbyte.rs"]
mod tests;
