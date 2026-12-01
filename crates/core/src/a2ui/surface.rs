use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::Message;

const ROOT: &str = "root";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surface {
    pub catalog_id: String,
    components: BTreeMap<String, Value>,
    data: Value,
}

impl Surface {
    pub fn of(messages: &[Message]) -> Self {
        let mut surface = Self::default();
        for message in messages {
            surface.apply(message);
        }
        surface
    }

    pub fn apply(&mut self, message: &Message) {
        match message {
            Message::CreateSurface(create) => {
                *self = Self {
                    catalog_id: create.catalog_id.clone(),
                    ..Self::default()
                };
                if let Some(data) = &create.data_model {
                    self.data = data.clone();
                }
                self.put(&create.components);
            }
            Message::UpdateComponents(update) => self.put(&update.components),
            Message::UpdateDataModel(update) => {
                let data = std::mem::take(&mut self.data);
                self.data = Self::written(data, &Self::tokens(&update.path), &update.value);
            }
            Message::DeleteSurface(_) => *self = Self::default(),
        }
    }

    fn put(&mut self, components: &[Value]) {
        for component in components {
            if let Some(id) = component["id"].as_str() {
                self.components.insert(id.to_string(), component.clone());
            }
        }
    }

    fn tokens(path: &str) -> Vec<String> {
        path.split('/')
            .skip(1)
            .filter(|_| path != "/")
            .map(|token| token.replace("~1", "/").replace("~0", "~"))
            .collect()
    }

    fn written(data: Value, tokens: &[String], value: &Value) -> Value {
        let Some((token, rest)) = tokens.split_first() else {
            return value.clone();
        };
        let removes = rest.is_empty() && value.is_null();
        match data {
            Value::Array(mut items) => {
                match token
                    .parse::<usize>()
                    .ok()
                    .filter(|index| *index < items.len())
                {
                    Some(index) if removes => {
                        items.remove(index);
                    }
                    Some(index) => {
                        let inner = std::mem::take(&mut items[index]);
                        items[index] = Self::written(inner, rest, value);
                    }
                    None if rest.is_empty() && !removes => items.push(value.clone()),
                    None => {}
                }
                Value::Array(items)
            }
            other => {
                let mut object = match other {
                    Value::Object(object) => object,
                    _ => Map::new(),
                };
                let inner = object.remove(token).unwrap_or_default();
                if !removes {
                    object.insert(token.clone(), Self::written(inner, rest, value));
                }
                Value::Object(object)
            }
        }
    }

    pub fn component(&self, id: &str) -> Option<&Value> {
        self.components.get(id)
    }

    pub fn root(&self) -> Option<&Value> {
        self.component(ROOT)
    }

    pub fn data(&self) -> &Value {
        &self.data
    }
}

#[cfg(test)]
#[path = "tests/surface.rs"]
mod tests;
