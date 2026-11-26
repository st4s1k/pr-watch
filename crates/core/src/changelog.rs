pub struct Changelog<'a>(pub &'a str);

impl Changelog<'_> {
    pub fn unreleased(&self) -> String {
        let mut lines = self
            .0
            .lines()
            .skip_while(|l| l.trim_end() != "## Unreleased");
        let section: Vec<&str> = lines
            .next()
            .into_iter()
            .chain(lines.take_while(|l| !l.starts_with("## ")))
            .collect();
        match section.is_empty() {
            true => String::new(),
            false => format!("{}\n", section.join("\n").trim_end()),
        }
    }

    pub fn files(&self) -> Vec<&str> {
        self.0
            .lines()
            .filter(|l| l.starts_with("- ["))
            .filter_map(|l| {
                l.split_once("](changelog/")?
                    .1
                    .split_once(".md)")
                    .map(|(name, _)| name)
            })
            .collect()
    }

    pub fn text(&self, stop: Option<&str>, read: impl FnMut(&str) -> Option<String>) -> String {
        let files = self.files();
        if files.is_empty() {
            return self.0.to_string();
        }
        let wanted = files.into_iter().take_while(|name| Some(*name) != stop);
        let texts = wanted.filter_map(read);
        std::iter::once(self.unreleased())
            .chain(texts)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
#[path = "tests/changelog.rs"]
mod tests;
