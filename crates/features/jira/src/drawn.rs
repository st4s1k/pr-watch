#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Busy,
    NoComment,
    Same,
    Edited,
    Posted,
}
