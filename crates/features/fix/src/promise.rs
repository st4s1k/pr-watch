use prw_types::failure::{refused, Failure};

pub(crate) struct Promise;

impl Promise {
    const WORDS: [&'static str; 7] = [
        "next push",
        "will be",
        "will reword",
        "before merge",
        "later",
        "i'll",
        "gets reworded",
    ];

    pub(crate) fn of(text: &str) -> bool {
        let lowered = text.to_lowercase().replace('\u{2019}', "'");
        let spaced = lowered
            .split(|letter: char| !letter.is_alphanumeric() && letter != '\'')
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let padded = format!(" {spaced} ");
        Self::WORDS
            .iter()
            .any(|word| padded.contains(&format!(" {word} ")))
    }

    pub(crate) fn kept_to(
        reply: Option<&str>,
        staged: impl FnOnce() -> Result<bool, Failure>,
    ) -> Result<(), Failure> {
        if !reply.is_some_and(Self::of) {
            return Ok(());
        }
        if staged()? {
            return Ok(());
        }
        Err(refused(
            "your reply promises later work and nothing is staged: say what is done, or stage it first (`git add`, or `--message-file <file>` for the commit message)",
        ))
    }
}

#[cfg(test)]
#[path = "tests/promise.rs"]
mod tests;
