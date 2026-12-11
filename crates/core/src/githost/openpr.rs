use prw_types::PrNumber;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenPr {
    pub number: PrNumber,
    pub title: String,
    pub by: String,
    pub head: String,
    pub base: String,
    pub state: String,
}
