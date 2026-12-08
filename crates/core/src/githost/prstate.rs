#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrState {
    Open,
    Merged { sha: String },
    Closed,
    Unknown,
}
