use serde::de::DeserializeOwned;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::tickets::TicketsError;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said(Option<Vec<(String, Value)>>);

pub struct Field {
    name: &'static str,
    value: Value,
    shown: bool,
}

impl Field {
    pub fn shown(name: &'static str, value: impl Serialize) -> Self {
        Self::of(name, value, true)
    }

    pub fn kept(name: &'static str, value: impl Serialize) -> Self {
        Self::of(name, value, false)
    }

    fn of(name: &'static str, value: impl Serialize, shown: bool) -> Self {
        Self {
            name,
            value: serde_json::to_value(value).unwrap_or_default(),
            shown,
        }
    }

    fn blank(&self) -> bool {
        match &self.value {
            Value::Null => true,
            Value::Bool(flag) => !flag,
            Value::String(text) => text.is_empty(),
            Value::Array(list) => list.is_empty(),
            Value::Object(map) => map.is_empty(),
            Value::Number(_) => false,
        }
    }
}

impl Said {
    fn pairs(&self) -> &[(String, Value)] {
        self.0.as_deref().unwrap_or_default()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.pairs()
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    pub fn part<T: DeserializeOwned + Default>(&self, key: &str) -> Result<T, TicketsError> {
        match self.get(key) {
            None | Some(Value::Null) => Ok(T::default()),
            Some(value) => T::deserialize(value).map_err(|why| {
                TicketsError::Unreadable(serde::de::Error::custom(format_args!("{key}: {why}")))
            }),
        }
    }

    #[must_use]
    pub fn shaped(&self, fields: Vec<Field>) -> Self {
        let built = self.0.is_none();
        let names: Vec<&str> = fields.iter().map(|field| field.name).collect();
        let mut out: Vec<(String, Value)> = Vec::with_capacity(fields.len() + self.pairs().len());
        for field in fields {
            let blank = field.blank();
            let value = match self.get(field.name) {
                Some(Value::Null) if blank => Value::Null,
                Some(_) => field.value,
                None if !blank || (built && field.shown) => field.value,
                None => continue,
            };
            out.push((field.name.to_string(), value));
        }
        out.extend(
            self.pairs()
                .iter()
                .filter(|(name, _)| names.iter().all(|one| **one != **name))
                .cloned(),
        );
        Self(Some(out))
    }
}

impl Serialize for Said {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.pairs().len()))?;
        for (name, value) in self.pairs() {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Said {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(Some(
            Map::deserialize(deserializer)?.into_iter().collect(),
        )))
    }
}
