use serde_json::Value;

use super::ticket::Person;
use crate::tokens::TokenPlace;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BoardLogin {
    pub site: String,
    pub email: String,
    pub has_token: bool,
    pub place: TokenPlace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JiraCredential {
    pub site: String,
    pub email: String,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HistoryChange {
    pub field: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl HistoryChange {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            field: raw["field"].as_str().unwrap_or("").to_string(),
            from: raw["fromString"].as_str().map(String::from),
            to: raw["toString"].as_str().map(String::from),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HistoryEntry {
    pub at: String,
    pub author: Person,
    pub items: Vec<HistoryChange>,
}

impl HistoryEntry {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            at: raw["created"].as_str().unwrap_or("").to_string(),
            author: Person::from_rest(&raw["author"]),
            items: raw["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(HistoryChange::from_rest)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Transition {
    pub id: String,
    pub name: String,
    pub to_name: String,
    pub to_category: String,
}

impl Transition {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            id: raw["id"].as_str().unwrap_or("").to_string(),
            name: raw["name"].as_str().unwrap_or("").to_string(),
            to_name: raw["to"]["name"].as_str().unwrap_or("").to_string(),
            to_category: raw["to"]["statusCategory"]["key"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusSpec {
    pub id: String,
    pub name: String,
    pub category: String,
}

impl StatusSpec {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            id: raw["id"].as_str().unwrap_or("").to_string(),
            name: raw["name"].as_str().unwrap_or("").to_string(),
            category: raw["statusCategory"]["key"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssueTypeSpec {
    pub id: String,
    pub name: String,
    pub subtask: bool,
}

impl IssueTypeSpec {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            id: raw["id"].as_str().unwrap_or("").to_string(),
            name: raw["name"].as_str().unwrap_or("").to_string(),
            subtask: raw["subtask"].as_bool().unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AllowedValue {
    pub id: String,
    pub label: String,
}

impl AllowedValue {
    pub fn from_rest(raw: &Value) -> Self {
        let label = ["value", "name", "id"]
            .iter()
            .find_map(|key| raw[*key].as_str())
            .unwrap_or("")
            .to_string();
        Self {
            id: raw["id"].as_str().unwrap_or("").to_string(),
            label,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FieldSpec {
    pub key: String,
    pub name: String,
    pub required: bool,
    pub has_default: bool,
    pub schema_type: String,
    pub items_type: String,
    pub custom: String,
    pub allowed: Vec<AllowedValue>,
}

impl FieldSpec {
    pub fn from_rest(raw: &Value) -> Self {
        let schema = &raw["schema"];
        Self {
            key: raw["fieldId"].as_str().unwrap_or("").to_string(),
            name: raw["name"].as_str().unwrap_or("").to_string(),
            required: raw["required"] == true,
            has_default: raw["hasDefaultValue"] == true,
            schema_type: schema["type"].as_str().unwrap_or("").to_string(),
            items_type: schema["items"].as_str().unwrap_or("").to_string(),
            custom: schema["custom"].as_str().unwrap_or("").to_string(),
            allowed: raw["allowedValues"]
                .as_array()
                .into_iter()
                .flatten()
                .map(AllowedValue::from_rest)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkTypeSpec {
    pub name: String,
    pub inward: String,
    pub outward: String,
}

impl LinkTypeSpec {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            name: raw["name"].as_str().unwrap_or("").to_string(),
            inward: raw["inward"].as_str().unwrap_or("").to_string(),
            outward: raw["outward"].as_str().unwrap_or("").to_string(),
        }
    }
}
