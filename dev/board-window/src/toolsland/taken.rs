#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    pub waits: String,
    pub behind: u64,
}
