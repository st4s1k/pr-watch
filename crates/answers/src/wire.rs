use std::collections::BTreeMap;
use std::fmt::Write as _;

use prw_types::whole::Whole;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub struct NullDefault;

impl NullDefault {
    pub fn read<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: Default + Deserialize<'de>,
    {
        Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
    }

    pub fn read_true<'de, D>(deserializer: D) -> Result<bool, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(true))
    }

    pub fn default_true() -> bool {
        true
    }

    pub fn is_false(value: &bool) -> bool {
        !*value
    }

    pub fn is_zero(value: &i64) -> bool {
        *value == 0
    }

    pub fn write_empty_as_null<S>(value: &str, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if value.is_empty() {
            serializer.serialize_none()
        } else {
            serializer.serialize_str(value)
        }
    }
}

pub struct WireNumber;

impl WireNumber {
    pub fn serialize<S>(value: &f64, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if value.fract() == 0.0 && value.abs() < 1e12 {
            Whole::of(*value).serialize(serializer)
        } else {
            value.serialize(serializer)
        }
    }

    pub fn serialize_opt<S>(value: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(number) => Self::serialize(number, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn serialize_map<S>(map: &BTreeMap<String, f64>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::SerializeMap;
        let mut out = serializer.serialize_map(Some(map.len()))?;
        for (key, value) in map {
            out.serialize_key(key)?;
            if value.fract() == 0.0 && value.abs() < 1e12 {
                out.serialize_value(&Whole::of(*value))?;
            } else {
                out.serialize_value(value)?;
            }
        }
        out.end()
    }
}

pub struct PercentEncode;

impl PercentEncode {
    pub fn encode(value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        for byte in value.bytes() {
            match byte {
                b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'.' | b'_' | b'~' => {
                    out.push(byte as char);
                }
                other => {
                    let _ = write!(out, "%{other:02X}");
                }
            }
        }
        out
    }
}
