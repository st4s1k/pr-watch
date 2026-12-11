use serde::de::Error as _;
use serde_json::Value;

pub(super) struct Fields<'a>(pub(super) &'a Value);

impl<'a> Fields<'a> {
    pub(super) fn list(text: &str) -> Result<Vec<Value>, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub(super) fn get(&self, name: &str) -> Fields<'a> {
        Fields(&self.0[name])
    }

    pub(super) fn text(&self, name: &str) -> String {
        self.0[name].as_str().unwrap_or_default().to_string()
    }

    pub(super) fn some_text(&self, name: &str) -> Option<String> {
        self.0[name].as_str().map(String::from)
    }

    pub(super) fn number(&self, name: &str) -> i64 {
        self.0[name].as_i64().unwrap_or(0)
    }

    pub(super) fn flag(&self, name: &str) -> bool {
        self.0[name].as_bool().unwrap_or(false)
    }

    pub(super) fn u64(&self, name: &str) -> u64 {
        self.0[name].as_u64().unwrap_or(0)
    }

    pub(super) fn id(&self) -> Result<u64, serde_json::Error> {
        self.0["id"]
            .as_u64()
            .ok_or_else(|| serde_json::Error::custom("an entry with no numeric id"))
    }

    pub(super) fn login_of(&self, name: &str) -> Option<String> {
        self.get(name).some_text("login")
    }

    pub(super) fn login(&self) -> String {
        self.login_of("author")
            .or_else(|| self.login_of("user"))
            .unwrap_or_default()
    }

    pub(super) fn each<T>(&self, name: &str, one: impl Fn(&Fields<'a>) -> T) -> Vec<T> {
        self.0[name]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| one(&Fields(item)))
            .collect()
    }
}
