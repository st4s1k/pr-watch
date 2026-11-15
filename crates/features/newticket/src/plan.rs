//! What Create sends to Jira, worked out from Jira's own create screen. A new ticket copies from its sibling (`like`)
//! every field the screen has that the sibling set, except the planning fields and the labels; the draft's own values
//! come on top. A field the screen requires that neither gives is missing: the chat asks for it, nothing is guessed.
use crate::Error;
use prw_core::jira::Jira;
use serde_json::{json, Map, Value};

const ISSUE: &str = "/rest/api/3/issue";
/// Fields Jira or the draft fill by themselves.
const AUTO: [&str; 5] = ["project", "issuetype", "summary", "description", "reporter"];

/// The plan of one Create, worked out from `jira`.
pub struct Plan<'a> {
    jira: &'a Jira,
}

impl<'a> Plan<'a> {
    pub fn new(jira: &'a Jira) -> Self {
        Self { jira }
    }

    /// (the type's id, the fields of its create screen) in `project`.
    pub fn createmeta(
        &self,
        project: &str,
        type_name: &str,
    ) -> Result<(String, Vec<Value>), Error> {
        let types = self
            .jira
            .get(&format!("{ISSUE}/createmeta/{project}/issuetypes"))?;
        let list = types["issueTypes"].as_array().cloned().unwrap_or_default();
        let found = list
            .iter()
            .find(|one| {
                one["name"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(type_name))
            })
            .or_else(|| {
                ["subtask", "sub-task"]
                    .contains(&type_name.to_lowercase().as_str())
                    .then(|| list.iter().find(|one| one["subtask"] == true))
                    .flatten()
            })
            .ok_or_else(|| {
                let names: Vec<&str> = list.iter().filter_map(|one| one["name"].as_str()).collect();
                Error::NoTicketType {
                    project: project.to_string(),
                    type_name: type_name.to_string(),
                    has: names.join(", "),
                }
            })?;
        let id = found["id"].as_str().unwrap_or("").to_string();
        let meta = self.jira.get(&format!(
            "{ISSUE}/createmeta/{project}/issuetypes/{id}?maxResults=200"
        ))?;
        Ok((id, meta["fields"].as_array().cloned().unwrap_or_default()))
    }

    /// The fields of the ticket `key` to copy from; none for no key.
    pub fn sibling(&self, key: &str) -> Result<Value, Error> {
        if key.is_empty() {
            return Ok(json!({}));
        }
        Ok(self.jira.get(&format!("{ISSUE}/{key}"))?["fields"].clone())
    }

    /// A custom field's value in the shape its kind takes: the id of a choice, a list of them, a list of strings, a number,
    /// an account, else what the skill's create_value gives or the text.
    fn custom(schema: &Value, value: &str, words: &str) -> Result<Value, Error> {
        let parts: Vec<&str> = value
            .split(',')
            .map(str::trim)
            .filter(|one| !one.is_empty())
            .collect();
        match schema["type"].as_str().unwrap_or("") {
            "array" => Ok(
                if ["option", "component", "version"]
                    .contains(&schema["items"].as_str().unwrap_or(""))
                {
                    json!(parts.iter().map(|id| json!({"id": id})).collect::<Vec<_>>())
                } else {
                    json!(parts)
                },
            ),
            "number" => value
                .parse::<f64>()
                .map(|n| json!(n))
                .map_err(|_| Error::NotANumber(value.to_string())),
            "user" => Ok(json!({"accountId": value})),
            _ => Ok(prw_jira::create_value(
                schema,
                &json!({"id": value, "value": words, "name": words}),
            )
            .unwrap_or_else(|| json!(value))),
        }
    }

    /// The draft's own values as Jira's fields. `me`: the account id "me" stands for.
    fn own(draft: &Value, meta: &[Value], me: &str) -> Result<Map<String, Value>, Error> {
        let given = &draft["fields"];
        let text = |name: &str| given[name].as_str().unwrap_or("");
        let mut fields = Map::new();
        if given["labels"]
            .as_array()
            .is_some_and(|labels| !labels.is_empty())
        {
            fields.insert("labels".into(), given["labels"].clone());
        }
        if !text("priority").is_empty() {
            let priority = text("priority");
            fields.insert(
                "priority".into(),
                if priority.chars().all(|c| c.is_ascii_digit()) {
                    json!({"id": priority})
                } else {
                    json!({"name": priority})
                },
            );
        }
        if !text("assignee").is_empty() {
            let account = if text("assignee") == "me" {
                me
            } else {
                text("assignee")
            };
            fields.insert("assignee".into(), json!({"accountId": account}));
        }
        if !text("sprint").is_empty() {
            let sprint = meta
                .iter()
                .find(|one| one["name"] == "Sprint")
                .ok_or(Error::NoSprintField)?;
            let id = sprint["fieldId"].as_str().unwrap_or("");
            let value = text("sprint");
            fields.insert(
                id.into(),
                value
                    .parse::<i64>()
                    .map_or_else(|_| json!(value), |n| json!(n)),
            );
        }
        for (id, value) in given.as_object().into_iter().flatten() {
            let Some(value) = value
                .as_str()
                .filter(|value| !value.is_empty() && id.starts_with("customfield_"))
            else {
                continue;
            };
            let words = draft["shown"][id].as_str().unwrap_or(value);
            let screen = meta.iter().find(|one| one["fieldId"] == id.as_str());
            fields.insert(
                id.clone(),
                screen.map_or(Ok(json!(value)), |one| {
                    Self::custom(&one["schema"], value, words)
                })?,
            );
        }
        Ok(fields)
    }

    /// Everything Create's POST carries as `fields`: the project, the type, the summary, the description (as ADF), the parent
    /// (the draft's, else the sibling's), what the sibling gives, then the draft's own.
    pub fn fields_of(
        draft: &Value,
        type_id: &str,
        meta: &[Value],
        like: &Value,
        me: &str,
    ) -> Result<Value, Error> {
        let given = &draft["fields"];
        let mut fields = json!({"project": {"key": given["project"]}, "issuetype": {"id": type_id}, "summary": given["summary"]});
        if draft["body"].as_str().is_some_and(|body| !body.is_empty()) {
            fields["description"] = prw_jira::markdown_to_adf(draft["body"].as_str().unwrap_or(""));
        }
        let parent = given["parent"]
            .as_str()
            .filter(|parent| !parent.is_empty())
            .or_else(|| like["parent"]["key"].as_str());
        if let Some(parent) = parent {
            fields["parent"] = json!({"key": parent});
        }
        let (copied, _, _) = prw_jira::copy_fields(meta, like);
        for (id, value) in copied {
            // labels are only those the ticket's own text supports, each shown in the draft: never a sibling's
            if id != "labels" {
                fields[id.as_str()] = value;
            }
        }
        for (id, value) in Self::own(draft, meta, me)? {
            fields[id.as_str()] = value;
        }
        Ok(fields)
    }

    /// The screen's required fields (no default) that `fields` does not fill.
    pub fn missing<'m>(meta: &'m [Value], fields: &Value) -> Vec<&'m Value> {
        meta.iter()
            .filter(|one| {
                let id = one["fieldId"].as_str().unwrap_or("");
                one["required"] == true
                    && one["hasDefaultValue"] != true
                    && fields.get(id).is_none()
                    && !AUTO.contains(&id)
            })
            .collect()
    }

    /// The words of the values a field takes; none when it takes any text.
    pub fn allowed(field: &Value) -> Vec<String> {
        field["allowedValues"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| {
                ["value", "name", "id"]
                    .iter()
                    .find_map(|name| value[*name].as_str())
                    .unwrap_or("")
                    .to_string()
            })
            .collect()
    }

    /// What Create would copy, leave and send, for the preview and `show`: {copied, left, missing, sends}; none while the draft has no
    /// project.
    pub fn of(&self, draft: &Value) -> Result<Option<Value>, Error> {
        let given = &draft["fields"];
        let project = given["project"].as_str().unwrap_or("");
        if project.is_empty() {
            return Ok(None);
        }
        let (type_id, meta) = self.createmeta(project, given["type"].as_str().unwrap_or("Task"))?;
        let like = self.sibling(given["like"].as_str().unwrap_or(""))?;
        let (_, copied, left) = prw_jira::copy_fields(&meta, &like);
        let names: Vec<String> = copied
            .iter()
            .map(|one| one.split('=').next().unwrap_or("").to_string())
            .collect();
        let fields = Self::fields_of(draft, &type_id, &meta, &like, "me")?;
        let lacks: Vec<&str> = Self::missing(&meta, &fields)
            .iter()
            .filter_map(|one| one["name"].as_str())
            .collect();
        let mut sends = fields;
        if let Some(all) = sends.as_object_mut() {
            all.remove("description");
            if all
                .get("assignee")
                .is_some_and(|one| one["accountId"] == "me")
            {
                all.insert("assignee".into(), json!({"accountId": "your own account"}));
            }
        }
        Ok(Some(
            json!({"copied": names, "left": left, "missing": lacks, "sends": sends}),
        ))
    }

    /// (Jira's link type name, true when the words are the inward ones) for the words of a link ("is blocked by").
    pub fn link_id(kinds: &[Value], kind: &str) -> Result<(String, bool), Error> {
        let low = kind.to_lowercase();
        let lower = |one: &Value, name: &str| one[name].as_str().unwrap_or("").to_lowercase();
        for one in kinds {
            if low == lower(one, "inward") {
                return Ok((one["name"].as_str().unwrap_or("").into(), true));
            }
            if low == lower(one, "outward") || low == lower(one, "name") {
                return Ok((one["name"].as_str().unwrap_or("").into(), false));
            }
        }
        let mut names: Vec<&str> = kinds
            .iter()
            .flat_map(|one| [one["inward"].as_str(), one["outward"].as_str()])
            .flatten()
            .collect();
        names.sort_unstable();
        names.dedup();
        Err(Error::NoLinkKind {
            kind: kind.to_string(),
            has: names.join(", "),
        })
    }

    /// The link types of the site.
    pub fn link_types(&self) -> Result<Vec<Value>, Error> {
        Ok(
            self.jira.get("/rest/api/3/issueLinkType")?["issueLinkTypes"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
        )
    }
}
