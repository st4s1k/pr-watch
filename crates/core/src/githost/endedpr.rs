use prw_types::PrNumber;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndedPr {
    pub repo: String,
    pub number: PrNumber,
    pub title: String,
    pub url: String,
    pub head: String,
    pub body: String,
    pub closed: String,
    pub merged: Option<String>,
}
