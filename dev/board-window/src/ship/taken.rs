#[derive(Clone, Debug, Default, PartialEq)]
pub enum Taken {
    #[default]
    Live,
    Busy,
    Waits {
        why: String,
        behind: u64,
    },
}

impl Taken {
    pub fn later(why: &str) -> String {
        format!("  the clone takes it later: {why}")
    }
}
