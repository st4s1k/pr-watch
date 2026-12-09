#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VisibleRepo {
    pub repo: String,
    pub private: bool,
}
