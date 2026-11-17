//! CHANGELOG.md as the index of `changelog/`: the `## Unreleased` section stays in it, each release is a file of its own
//! (`changelog/v1.380.0.md`), and one line per file links it (`- [v1.380.0](changelog/v1.380.0.md) · 2026-11-17 · titles`).
//! The text the dashboard reads is the Unreleased section and then every file, newest first, as the one file used to be.

/// The text of a CHANGELOG.md.
pub struct Changelog<'a>(pub &'a str);

impl Changelog<'_> {
    /// The `## Unreleased` section, heading included; empty when there is none.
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

    /// The names of the files its lines link, in the order of the lines: `v1.380.0` of `- [v1.380.0](changelog/v1.380.0.md) · …`.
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

    /// The Unreleased section, then the text of each file `read` gives, newest first, up to the file named `stop` (not
    /// included; none: all). A file that cannot be read is left out. A changelog that links no file is from before the split:
    /// its own text.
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
