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

impl Stuck {
    pub(crate) fn from_line(
        stage: &'static str,
        since: Timestamp,
        usual: f64,
        step: Option<Timestamp>,
    ) -> Stuck {
        Stuck {
            stage,
            since,
            usual,
            sha: String::new(),
            id: since.as_millisecond().to_string(),
            step,
        }
    }
}
