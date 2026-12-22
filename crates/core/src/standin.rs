use std::time::Duration;

pub struct StandIn(pub &'static str);

impl StandIn {
    pub fn secs_or(&self, own: u64) -> Duration {
        let given = std::env::var(self.0)
            .ok()
            .and_then(|secs| secs.parse().ok());
        Duration::from_secs(given.unwrap_or(own))
    }
}

#[cfg(test)]
#[path = "tests/standin.rs"]
mod tests;
