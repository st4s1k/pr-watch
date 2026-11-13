//! The words of prw as a list, and `prw <word> --help`: it answers whether the word exists. A word a session may run
//! says what it does in its kind's table (`prw guard words <kind>`); the others say where to read the list.
use prw_core::action::Word;
use prw_core::wire::{usage, Reply};

use crate::settingswords;

/// Whether `word` is a word of prw that `help` lists, or a switch (`<id>-on`, `<id>-off`; `prw switches` lists them).
pub fn known(word: &str) -> bool {
    Word::parse(word).is_some_and(Word::listed) || settingswords::is_switch(word)
}

/// The line that says a word is not one of prw's, with the list.
pub fn unknown(words: &[&str]) -> String {
    let listed: Vec<&str> = Word::ALL
        .iter()
        .filter(|word| word.listed())
        .map(|word| word.as_str())
        .collect();
    format!(
        "{} is not a word of prw: {}, and the switches `<id>-on` and `<id>-off`",
        words.join(" "),
        listed.join(", ")
    )
}

/// `prw <word> --help`: exit 0 for a word of prw, with what it does where a session's table says.
pub fn answer(words: &[&str]) -> Reply {
    let Some(first) = words.first().filter(|first| known(first)) else {
        return Err(usage(unknown(words)));
    };
    Ok(match Word::parse(first).and_then(prw_guard::says) {
        Some(says) => {
            format!("prw {first}: {says}\n`prw guard words <kind>` lists the words of a session.\n")
        }
        None => format!(
            "prw {first}: a word of prw. `prw guard words <kind>` lists the words of a session.\n"
        ),
    })
}

#[cfg(test)]
#[path = "tests/help.rs"]
mod tests;
