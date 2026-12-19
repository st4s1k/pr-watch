use jiff::Timestamp;

#[derive(Clone, Debug, PartialEq)]
pub struct Stuck {
    pub stage: &'static str,
    pub since: Timestamp,
    pub usual: f64,
    pub sha: String,
    pub id: String,
    pub step: Option<Timestamp>,
}
