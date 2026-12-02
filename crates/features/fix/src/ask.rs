use prw_pr::picture::Thread;

pub(crate) struct Ask;

impl Ask {
    const WORDS: [&'static str; 4] = ["commit message", "commit msg", "reword", "squash message"];

    pub(crate) fn about_message(thread: &Thread) -> bool {
        std::iter::once(thread.body.as_str())
            .chain(
                thread
                    .comments
                    .iter()
                    .filter(|say| !say.mine)
                    .map(|say| say.text.as_str()),
            )
            .any(|text| {
                let text = text.to_lowercase();
                Self::WORDS.iter().any(|word| text.contains(word))
            })
    }
}

#[cfg(test)]
#[path = "tests/ask.rs"]
mod tests;
