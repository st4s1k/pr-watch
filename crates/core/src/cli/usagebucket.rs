#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UsageBucket {
    pub id: String,
    pub name: String,
    pub window: String,
    pub remaining_fraction: f64,
    pub reset_time: String,
}

impl UsageBucket {
    pub fn remaining_percent(&self) -> f64 {
        (self.remaining_fraction.clamp(0.0, 1.0) * 100.0).round()
    }

    pub fn used_percent(&self) -> f64 {
        ((1.0 - self.remaining_fraction.clamp(0.0, 1.0)) * 100.0).round()
    }
}
