use serde::ser::{SerializeMap, Serializer};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JiraPage<'a> {
    is_last: bool,
    issues: Issues<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_page_token: Option<String>,
}

struct Issues<'a> {
    found: &'a [&'a Value],
    asked: Option<&'a [&'a str]>,
}

struct Issue<'a> {
    whole: &'a Value,
    asked: &'a [&'a str],
}

struct Fields<'a> {
    whole: &'a serde_json::Map<String, Value>,
    asked: &'a [&'a str],
}

impl<'a> JiraPage<'a> {
    pub(crate) fn of(
        found: &'a [&'a Value],
        from: usize,
        size: usize,
        asked: Option<&'a [&'a str]>,
    ) -> Self {
        let upto = (from + size).min(found.len());
        Self {
            is_last: upto >= found.len(),
            issues: Issues {
                found: found.get(from..upto).unwrap_or_default(),
                asked,
            },
            next_page_token: (upto < found.len()).then(|| upto.to_string()),
        }
    }

    pub(crate) fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

impl Serialize for Issues<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.asked {
            None => serializer.collect_seq(self.found),
            Some(asked) => {
                serializer.collect_seq(self.found.iter().map(|whole| Issue { whole, asked }))
            }
        }
    }
}

impl Serialize for Issue<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Some(members) = self.whole.as_object() else {
            return self.whole.serialize(serializer);
        };
        let mut map = serializer.serialize_map(Some(members.len()))?;
        for (name, value) in members {
            match (name.as_str(), value.as_object()) {
                ("fields", Some(whole)) => map.serialize_entry(
                    name,
                    &Fields {
                        whole,
                        asked: self.asked,
                    },
                )?,
                _ => map.serialize_entry(name, value)?,
            }
        }
        map.end()
    }
}

impl Serialize for Fields<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            self.whole
                .iter()
                .filter(|(name, _)| self.asked.contains(&name.as_str())),
        )
    }
}
