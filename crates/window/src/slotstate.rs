use crate::tool::Tool;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct SlotState {
    pub tools: Vec<Tool>,
    pub open: Option<Tool>,
}
