use serde::Deserialize;
use serde_json::Value;

use super::MessageError;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSurface {
    pub surface_id: String,
    #[serde(default)]
    pub catalog_id: String,
    #[serde(default)]
    pub components: Vec<Value>,
    #[serde(default)]
    pub data_model: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateComponents {
    pub surface_id: String,
    pub components: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDataModel {
    pub surface_id: String,
    #[serde(default)]
    pub path: String,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSurface {
    pub surface_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Message {
    CreateSurface(CreateSurface),
    UpdateComponents(UpdateComponents),
    UpdateDataModel(UpdateDataModel),
    DeleteSurface(DeleteSurface),
}

#[derive(Deserialize)]
struct Line {
    version: String,
    #[serde(flatten)]
    message: Message,
}

impl Message {
    pub const VERSION: &'static str = "1.0";

    pub fn of(line: Value) -> Result<Message, MessageError> {
        let line: Line = serde_json::from_value(line)?;
        if line.version != Self::VERSION {
            return Err(MessageError::OtherVersion(line.version));
        }
        Ok(line.message)
    }

    pub fn surface_id(&self) -> &str {
        match self {
            Message::CreateSurface(one) => &one.surface_id,
            Message::UpdateComponents(one) => &one.surface_id,
            Message::UpdateDataModel(one) => &one.surface_id,
            Message::DeleteSurface(one) => &one.surface_id,
        }
    }
}

#[cfg(test)]
#[path = "tests/message.rs"]
mod tests;
