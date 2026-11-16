/// What the live folder (the clone the runners run from) did when asked to take main: it waits, and why; or it moved, and the
/// tools' files that changed (none when it held main already). `behind`: main's commits it lacks
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    pub waits: String,
    pub moved: Vec<String>,
    pub behind: u64,
}
