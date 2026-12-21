use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JiraPage<'a> {
    is_last: bool,
    issues: &'a [&'a Value],
    #[serde(skip_serializing_if = "Option::is_none")]
    next_page_token: Option<String>,
}

impl<'a> JiraPage<'a> {
    pub(crate) fn of(found: &'a [&'a Value], from: usize, size: usize) -> Self {
        let upto = (from + size).min(found.len());
        Self {
            is_last: upto >= found.len(),
            issues: found.get(from..upto).unwrap_or_default(),
            next_page_token: (upto < found.len()).then(|| upto.to_string()),
        }
    }

    pub(crate) fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}
