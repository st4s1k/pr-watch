use serde_json::{json, Value};

use super::function::Function;
use super::Surface;

const INDEX: &str = "@index";
const NOT_VALID: &str = "Not valid";

pub struct Dynamic<'a> {
    pub surface: &'a Surface,
    pub scope: &'a str,
}

impl Dynamic<'_> {
    pub fn pointer(&self, binding: &str) -> String {
        if binding.starts_with('/') {
            binding.to_owned()
        } else if binding.is_empty() {
            self.scope.to_owned()
        } else {
            format!("{}/{binding}", self.scope)
        }
    }

    pub fn value(&self, value: &Value) -> Value {
        if let Some(path) = value.get("@path").and_then(Value::as_str) {
            let at = self.pointer(path);
            let data = self.surface.data();
            let found = if at.is_empty() || at == "/" {
                Some(data)
            } else {
                data.pointer(&at)
            };
            return found.cloned().unwrap_or(Value::Null);
        }
        if let Some(name) = value.get("@call").and_then(Value::as_str) {
            let args = &value["args"];
            if name == INDEX {
                return json!(self.index() + self.number(&args["offset"]));
            }
            return Function::of(name).map_or(Value::Null, |function| function.run(self, args));
        }
        value.clone()
    }

    pub fn string(&self, value: &Value) -> String {
        Self::text_of(&self.value(value))
    }

    pub fn flag(&self, value: &Value) -> bool {
        match self.value(value) {
            Value::Bool(on) => on,
            Value::Object(result) => result
                .get("valid")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            _ => false,
        }
    }

    pub fn number(&self, value: &Value) -> f64 {
        match self.value(value) {
            Value::Number(number) => number.as_f64().unwrap_or_default(),
            Value::String(text) => text.trim().parse().unwrap_or_default(),
            _ => 0.0,
        }
    }

    pub fn strings(&self, value: &Value) -> Vec<String> {
        match self.value(value) {
            Value::Array(items) => items.iter().map(Self::text_of).collect(),
            _ => Vec::new(),
        }
    }

    pub fn children(&self, component: &Value) -> Vec<(String, String)> {
        let list = component.get("children").unwrap_or(&Value::Null);
        if let Some(ids) = list.as_array() {
            return ids
                .iter()
                .filter_map(Value::as_str)
                .map(|id| (id.to_owned(), self.scope.to_owned()))
                .collect();
        }
        let (Some(id), Some(path)) = (list["componentId"].as_str(), list["path"].as_str()) else {
            return Vec::new();
        };
        let at = self.pointer(path);
        let count = self
            .surface
            .data()
            .pointer(&at)
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        (0..count)
            .map(|index| (id.to_owned(), format!("{at}/{index}")))
            .collect()
    }

    pub fn fault(&self, component: &Value) -> String {
        let Some(rules) = component["@checks"].as_array() else {
            return String::new();
        };
        rules
            .iter()
            .find(|rule| !self.flag(&rule["condition"]))
            .map(|rule| rule["message"].as_str().unwrap_or(NOT_VALID).to_owned())
            .unwrap_or_default()
    }

    pub(crate) fn text_of(value: &Value) -> String {
        match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            Value::Bool(on) => on.to_string(),
            _ => String::new(),
        }
    }

    fn index(&self) -> f64 {
        self.scope
            .rsplit('/')
            .next()
            .and_then(|last| last.parse::<u32>().ok())
            .map_or(0.0, f64::from)
    }
}

#[cfg(test)]
#[path = "tests/dynamic.rs"]
mod tests;
