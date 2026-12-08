use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Met {
    #[serde(skip)]
    pub text: String,
    pub by: String,
    pub at: String,
}
