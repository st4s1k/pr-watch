use crate::Error;
use prw_core::jira::metadata::{FieldSpec, LinkTypeSpec};
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::TicketKey;
use serde_json::{json, Map, Value};

const AUTO: [&str; 5] = ["project", "issuetype", "summary", "description", "reporter"];

pub struct Plan<'a> {
    board: &'a dyn TicketBoard,
}

impl<'a> Plan<'a> {
    pub fn new(board: &'a dyn TicketBoard) -> Self {
        Self { board }
    }

    pub fn createmeta(
        &self,
        project: &str,
        type_name: &str,
    ) -> Result<(String, Vec<FieldSpec>), Error> {
        let list = self.board.issue_types(project)?;
        let found = list
            .iter()
            .find(|one| one.name.eq_ignore_ascii_case(type_name))
            .or_else(|| {
                ["subtask", "sub-task"]
                    .contains(&type_name.to_lowercase().as_str())
                    .then(|| list.iter().find(|one| one.subtask))
                    .flatten()
            })
            .ok_or_else(|| {
                let names: Vec<&str> = list.iter().map(|one| one.name.as_str()).collect();
                Error::NoTicketType {
                    project: project.to_string(),
                    type_name: type_name.to_string(),
                    has: names.join(", "),
                }
            })?;
        let id = found.id.clone();
        let meta = self.board.create_fields(project, &id)?;
        Ok((id, meta))
    }

    pub fn sibling(&self, key: &str) -> Result<Option<Ticket>, Error> {
        if key.is_empty() {
            return Ok(None);
        }
        let ticket: TicketKey = key.parse()?;
        Ok(Some(self.board.read_ticket(&ticket, TicketScope::Full)?))
    }

    fn custom(field: &FieldSpec, value: &str, words: &str) -> Result<Value, Error> {
        let parts: Vec<&str> = value
            .split(',')
            .map(str::trim)
            .filter(|one| !one.is_empty())
            .collect();
        if field.schema_type == "array" {
            let option_items = matches!(
                field.items_type.as_str(),
                "option" | "component" | "version"
            );
            Ok(if option_items {
                json!(parts.iter().map(|id| json!({"id": id})).collect::<Vec<_>>())
            } else {
                json!(parts)
            })
        } else if field.schema_type == "number" {
            value
                .parse::<f64>()
                .map(|n| json!(n))
                .map_err(|_| Error::NotANumber(value.to_string()))
        } else if field.schema_type == "user" {
            Ok(json!({"accountId": value}))
        } else {
            Ok(prw_jira::create_value_for(
                field,
                &json!({"id": value, "value": words, "name": words}),
            )
            .unwrap_or_else(|| json!(value)))
        }
    }

    fn own(draft: &Value, meta: &[FieldSpec], me: &str) -> Result<Map<String, Value>, Error> {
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
                .find(|one| one.name == "Sprint")
                .ok_or(Error::NoSprintField)?;
            let id = sprint.key.as_str();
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
            let screen = meta.iter().find(|one| one.key == id.as_str());
            fields.insert(
                id.clone(),
                screen.map_or(Ok(json!(value)), |one| Self::custom(one, value, words))?,
            );
        }
        Ok(fields)
    }

    pub fn fields_of(
        draft: &Value,
        type_id: &str,
        meta: &[FieldSpec],
        like: Option<&Ticket>,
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
            .or_else(|| {
                like.and_then(|ticket| ticket.parent.as_ref())
                    .map(|parent| parent.key.as_str())
            });
        if let Some(parent) = parent {
            fields["parent"] = json!({"key": parent});
        }
        let raw_like = like.map_or(&Value::Null, |ticket| &ticket.raw_fields);
        let (copied, _, _) = prw_jira::copy_spec_fields(meta, raw_like);
        for (id, value) in copied {
            if id != "labels" {
                fields[id.as_str()] = value;
            }
        }
        for (id, value) in Self::own(draft, meta, me)? {
            fields[id.as_str()] = value;
        }
        Ok(fields)
    }

    pub fn missing<'m>(meta: &'m [FieldSpec], fields: &Value) -> Vec<&'m FieldSpec> {
        meta.iter()
            .filter(|one| {
                let id = one.key.as_str();
                one.required && !one.has_default && fields.get(id).is_none() && !AUTO.contains(&id)
            })
            .collect()
    }

    pub fn allowed(field: &FieldSpec) -> Vec<String> {
        field
            .allowed
            .iter()
            .map(|value| value.label.clone())
            .collect()
    }

    pub fn of(&self, draft: &Value) -> Result<Option<Value>, Error> {
        let given = &draft["fields"];
        let project = given["project"].as_str().unwrap_or("");
        if project.is_empty() {
            return Ok(None);
        }
        let (type_id, meta) = self.createmeta(project, given["type"].as_str().unwrap_or("Task"))?;
        let like = self.sibling(given["like"].as_str().unwrap_or(""))?;
        let raw_like = like
            .as_ref()
            .map_or(&Value::Null, |ticket| &ticket.raw_fields);
        let (_, copied, left) = prw_jira::copy_spec_fields(&meta, raw_like);
        let names: Vec<String> = copied
            .iter()
            .map(|one| one.split('=').next().unwrap_or("").to_string())
            .collect();
        let fields = Self::fields_of(draft, &type_id, &meta, like.as_ref(), "me")?;
        let lacks: Vec<&str> = Self::missing(&meta, &fields)
            .iter()
            .map(|one| one.name.as_str())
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

    pub fn link_id(kinds: &[LinkTypeSpec], kind: &str) -> Result<(String, bool), Error> {
        let low = kind.to_lowercase();
        for one in kinds {
            if low == one.inward.to_lowercase() {
                return Ok((one.name.clone(), true));
            }
            if low == one.outward.to_lowercase() || low == one.name.to_lowercase() {
                return Ok((one.name.clone(), false));
            }
        }
        let mut names: Vec<&str> = kinds
            .iter()
            .flat_map(|one| [one.inward.as_str(), one.outward.as_str()])
            .filter(|name| !name.is_empty())
            .collect();
        names.sort_unstable();
        names.dedup();
        Err(Error::NoLinkKind {
            kind: kind.to_string(),
            has: names.join(", "),
        })
    }

    pub fn link_types(&self) -> Result<Vec<LinkTypeSpec>, Error> {
        Ok(self.board.link_types()?)
    }
}
