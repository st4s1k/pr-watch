use serde::de::Error as _;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub total_count: u64,
    pub nodes: Vec<T>,
}

impl<T> Page<T> {
    pub fn check(&self, first: u64) -> Result<(), serde_json::Error> {
        if self.nodes.len() as u64 != self.total_count.min(first) {
            return Err(serde_json::Error::custom(format!(
                "{} of {} nodes",
                self.nodes.len(),
                self.total_count
            )));
        }
        Ok(())
    }

    pub fn whole(self, first: u64) -> Result<Vec<T>, serde_json::Error> {
        self.check(first)?;
        Ok(self.nodes)
    }
}
