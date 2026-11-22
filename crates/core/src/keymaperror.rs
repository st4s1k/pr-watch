//! The rule a map of changed keys breaks.

/// The rule a map of changed keys breaks, in words for the one who typed it.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyMapError {
    #[error("The keys are an object of action names and keys.")]
    NotAnObject,
    #[error("At most {0} actions have a key of their own.")]
    TooMany(usize),
    #[error("`{0}` is not an action name.")]
    NotAName(String),
    #[error("`{0}`: the key is text, or \"\" for none.")]
    NotText(String),
    #[error("`{0}`: not a key.")]
    NotAKey(String),
    #[error("`{0}`: a key needs Cmd, Ctrl or Alt.")]
    NeedsModifier(String),
    #[error("`{key}` is on {first} and {last}.")]
    OnTwo {
        key: String,
        first: String,
        last: String,
    },
}
