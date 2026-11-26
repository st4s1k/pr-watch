#[derive(Clone, Debug, PartialEq)]
pub enum Cure {
    Done { words: String, sha: String },
    Again,
    Held,
    Left,
    Stopped,
}
