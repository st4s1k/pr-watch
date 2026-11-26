#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    pub waits: String,
    pub moved: Vec<String>,
    pub behind: u64,
}
