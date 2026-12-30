use prw_core::environment::Environment;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::jira::confluence;
use prw_core::ticketboard::TicketBoard;
use serde_json::{json, Map, Value};

use crate::defaults::Defaults;
use crate::fields::{broken, field, whole};
use crate::file::ConfigFile;
use crate::githubchecks::GithubChecks;
use crate::refconfluence::RefConfluence;
use crate::refs::Kind;
use crate::rows::{self, Rows};
use crate::workinghours::WorkingHours;
use crate::{github, pattern};

pub type Errors = Map<String, Value>;

pub(crate) struct Form {
    pub raw: Value,
    pub clean: Map<String, Value>,
    pub errors: Errors,
    pub top: Value,
}

impl Form {
    fn of(raw: &Value) -> Self {
        let raw = ConfigFile::moved(raw);
        let clean = raw
            .as_object()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|(key, _)| !key.starts_with('_'))
            .collect();
        Self {
            raw,
            clean,
            errors: Map::new(),
            top: Value::Object(Defaults::top()),
        }
    }

    pub(crate) fn check(&mut self, key: &str, value: &Value) -> bool {
        let problem = field(key).and_then(|rule| broken(rule, value));
        if let Some(text) = problem {
            self.errors.insert(key.into(), json!(text));
        }
        problem.is_none()
    }

    pub(crate) fn text(&mut self, key: &str) -> String {
        let text = self.raw[key]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map_or_else(
                || self.top[key].as_str().unwrap_or("").to_string(),
                str::to_string,
            );
        self.clean.insert(key.into(), json!(text));
        text
    }

    pub(crate) fn number(&mut self, at: &str, source: &Value, defaults: &Value) -> Value {
        let value = Defaults::given(at.rsplit('.').next().unwrap_or(at), source, defaults);
        if self.check(at, &value) {
            whole(&value).map_or(value, |n| json!(n))
        } else {
            value
        }
    }

    pub(crate) fn list(&self, key: &str) -> Vec<String> {
        match &self.raw[key] {
            Value::String(text) => text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect(),
            Value::Array(items) => items
                .iter()
                .filter_map(|i| i.as_str().map(String::from))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn review(&mut self) -> Value {
        let own = if self.raw["auto_review"].is_object() {
            self.raw["auto_review"].clone()
        } else {
            json!({})
        };
        let defaults = Defaults::auto_review();
        let mut found = Map::new();
        for key in ["on", "background"] {
            found.insert(
                key.into(),
                json!(Defaults::truthy(&Defaults::given(key, &own, &defaults))),
            );
        }
        for key in [
            "session_minutes",
            "stay_open_minutes",
            "quiet_minutes",
            "max_wait",
        ] {
            found.insert(
                key.into(),
                self.number(&format!("auto_review.{key}"), &own, &defaults),
            );
        }
        let at_once = if own["at_once"].is_object() {
            own["at_once"].clone()
        } else {
            json!({})
        };
        let queues: Map<String, Value> = ["prs", "mine"]
            .iter()
            .map(|queue| {
                (
                    queue.to_string(),
                    self.number(
                        &format!("auto_review.at_once.{queue}"),
                        &at_once,
                        &defaults["at_once"],
                    ),
                )
            })
            .collect();
        found.insert("at_once".into(), Value::Object(queues));
        found.insert(
            "mine".into(),
            json!({"on": own["mine"]["on"].as_bool().unwrap_or(true)}),
        );
        for key in ["models", "model", "effort"] {
            if !Defaults::empty(&own[key]) {
                found.insert(key.into(), own[key].clone());
            }
        }
        let busy = Defaults::given("when_busy", &own, &defaults)
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        self.check("auto_review.when_busy", &json!(busy));
        found.insert("when_busy".into(), json!(busy));
        for key in ["max_lines", "max_per_day"] {
            let value = self.number(&format!("auto_review.{key}"), &own, &defaults);
            found.insert(
                key.into(),
                if value == json!(0) {
                    Value::Null
                } else {
                    value
                },
            );
        }
        Value::Object(found)
    }

    pub(crate) fn hours(&mut self, top: &Value) {
        let saved = WorkingHours::saved(&self.raw);
        let mut working = Map::new();
        working.insert("on".into(), json!(WorkingHours::is_on(&self.raw)));
        for end in ["from", "to"] {
            let value = Defaults::given(end, &saved, &top["working_hours"]);
            let shown = value
                .as_str()
                .and_then(pattern::hhmm)
                .map_or_else(|| value.clone(), |text| json!(text));
            working.insert(end.into(), shown);
            self.check(&format!("working_hours.{end}"), &value);
        }
        self.clean
            .insert("working_hours".into(), Value::Object(working));
    }

    pub(crate) fn blocks(&mut self) {
        for (name, defaults) in Defaults::blocks() {
            let told = if self.raw[name].is_object() {
                self.raw[name].clone()
            } else {
                json!({})
            };
            let mut block = Map::new();
            for (key, _) in defaults.as_object().into_iter().flatten() {
                let at = format!("{name}.{key}");
                let value = if field(&at)
                    .is_some_and(|rule| matches!(rule.test, crate::fields::Test::Number { .. }))
                {
                    self.number(&at, &told, &defaults)
                } else {
                    Defaults::given(key, &told, &defaults)
                };
                block.insert(key.clone(), value);
            }
            self.clean.insert(name.into(), Value::Object(block));
        }
        if let Some(raw_slack) = self.raw["slack"].as_object() {
            if let Some(slack) = self.clean.get_mut("slack").and_then(Value::as_object_mut) {
                if let Some(client_id) = raw_slack.get("client_id").and_then(Value::as_str) {
                    let trimmed = client_id.trim();
                    if !trimmed.is_empty() {
                        slack.insert("client_id".into(), json!(trimmed));
                    }
                }
                if let Some(text) = slack
                    .get("channels")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                {
                    let items: Vec<Value> = text
                        .split([',', '\n'])
                        .map(str::trim)
                        .map(|entry| entry.strip_prefix('#').unwrap_or(entry).trim())
                        .filter(|entry| !entry.is_empty())
                        .map(|entry| json!(entry))
                        .collect();
                    slack.insert("channels".into(), Value::Array(items));
                }
            }
        }
        let method = self.clean["auto_merge"]["method"].clone();
        self.check("auto_merge.method", &method);
    }

    fn environments(&mut self, entry: &Value, field: &str, cleaned: &mut Map<String, Value>) {
        let listed = entry["environments"].as_array().into_iter().flatten();
        let mut kept = Vec::new();
        for one in listed {
            let Some(found) = Environment::of(one) else {
                self.errors.entry(field.to_string()).or_insert_with(|| {
                    json!("environments: each needs a name, repo, file and pattern")
                });
                continue;
            };
            match found.problem() {
                Some(problem) => {
                    self.errors.entry(field.to_string()).or_insert_with(|| {
                        json!(format!("environments: {}: {problem}", found.name))
                    });
                }
                None => kept.push(found.json()),
            }
        }
        if !kept.is_empty() {
            cleaned.insert("environments".into(), Value::Array(kept));
        }
    }

    pub(crate) fn repos(&mut self) -> Vec<Value> {
        let (mut found, mut names): (Vec<Value>, Vec<String>) = (Vec::new(), Vec::new());
        let legacy_host = self.raw["github_host"]
            .as_str()
            .map(str::trim)
            .filter(|host| !host.is_empty() && *host != "github.com")
            .unwrap_or("")
            .to_string();
        let entries = self.raw["repos"].as_array().cloned().unwrap_or_default();
        for (index, entry) in entries.iter().enumerate() {
            let text = |key: &str| entry[key].as_str().unwrap_or("").trim().to_string();
            let repo = text("repo");
            let typed = text("name");
            let name = crate::repos::shown_name(entry);
            let raw_host = text("host");
            let host = if raw_host.is_empty() {
                legacy_host.clone()
            } else {
                raw_host
            };
            let field = format!("repos.{index}");
            if let Some(problem) = Rows::repo_problem(&repo, &name, &host, &names) {
                self.errors.insert(field.clone(), json!(problem));
            }
            names.push(name.clone());
            let mut cleaned = Map::new();
            cleaned.insert("repo".into(), json!(repo));
            if !typed.is_empty() {
                cleaned.insert("name".into(), json!(typed));
            }
            if entry["auto_review"] == json!(false) {
                cleaned.insert("auto_review".into(), json!(false));
            }
            if let Some(level) = entry["review_level"]
                .as_str()
                .filter(|l| rows::LEVEL_NAMES.contains(l))
            {
                cleaned.insert("review_level".into(), json!(level));
            }
            for key in rows::RULE_SWITCHES {
                if let Some(on) = entry[key].as_bool() {
                    cleaned.insert(key.into(), json!(on));
                }
            }
            let check = entry["auto_rebase"]["check"].as_str().map_or("", str::trim);
            if !check.is_empty() {
                cleaned.insert("auto_rebase".into(), json!({"check": check}));
            }
            self.environments(entry, &field, &mut cleaned);
            let folder = text("folder");
            if !folder.is_empty() {
                cleaned.insert("folder".into(), json!(folder));
                if !ConfigFile::expand(&folder).join(".git").exists()
                    && !self.errors.contains_key(&field)
                {
                    self.errors.insert(
                        field.clone(),
                        json!(format!("local folder: {folder} is not a git folder")),
                    );
                }
            }
            if !host.is_empty() && host != "github.com" {
                cleaned.insert("host".into(), json!(host));
            }
            let group = text("reviewer_group");
            if !group.is_empty() {
                cleaned.insert("reviewer_group".into(), json!(group));
            }
            let own = text("me");
            if !own.is_empty() {
                cleaned.insert("me".into(), json!(own));
            }
            found.push(Value::Object(cleaned));
        }
        found
    }

    fn top_number(&mut self, key: &str, top: &Value) {
        let raw = self.raw.clone();
        let value = self.number(key, &raw, top);
        self.clean.insert(key.into(), value);
    }

    fn general(&mut self, top: &Value) {
        let label = self.text("label");
        self.check("label", &json!(label));
        self.top_number("check_interval", top);
        for key in [
            "auto_update",
            "update_beta",
            "update_show_whats_new",
            "session_list",
            "phone_access",
        ] {
            let on = Defaults::truthy(&Defaults::given(key, &self.raw, top));
            self.clean.insert(key.into(), json!(on));
        }
        if !creatable(&self.text("tickets_dir")) {
            self.errors
                .insert("tickets_dir".into(), json!("cannot be created here"));
        }
    }

    fn jira_and_refs(&mut self, git: Option<&dyn Git>, board: Option<&dyn TicketBoard>) {
        let site = self.text("jira_site").trim_end_matches('/').to_string();
        self.clean.insert("jira_site".into(), json!(site));
        self.check("jira_site", &json!(site));
        self.text("jira_team");
        let group = self.raw["default_reviewer_group"]
            .as_str()
            .filter(|group| !group.is_empty())
            .map(|group| json!(group));
        if let Some(group) = group {
            self.clean.insert("default_reviewer_group".into(), group);
        } else {
            self.clean.remove("default_reviewer_group");
        }
        let refs = self.list("reference_repos");
        if let Some(text) = reference_problem(&refs, git, &site, board) {
            self.errors.insert("reference_repos".into(), json!(text));
        }
        self.clean.insert("reference_repos".into(), json!(refs));
    }

    fn approval_skip_checks(&mut self) {
        let skips = self.list("approval_skip_checks");
        let all_text = self.raw["approval_skip_checks"]
            .as_array()
            .is_none_or(|items| {
                items
                    .iter()
                    .all(|i| i.as_str().is_some_and(|t| !t.trim().is_empty()))
            });
        if all_text {
            self.clean.insert(
                "approval_skip_checks".into(),
                json!(skips.iter().map(|s| s.trim()).collect::<Vec<_>>()),
            );
        } else {
            self.errors.insert(
                "approval_skip_checks".into(),
                json!("check names, one per line"),
            );
        }
    }

    fn review_settings(&mut self, top: &Value) {
        let review = self.review();
        self.clean.insert("auto_review".into(), review);
        let level = Defaults::given("review_level", &self.raw, top)
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        self.check("review_level", &json!(level));
        self.clean.insert("review_level".into(), json!(level));
    }

    fn switches(&mut self, top: &Value) {
        for key in Defaults::SWITCH_KEYS {
            let switch = if self.raw[key].is_object() {
                self.raw[key].clone()
            } else {
                json!({})
            };
            let parts: Map<String, Value> = top[key]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(part, _)| {
                    (
                        part.clone(),
                        json!(Defaults::given(part, &switch, &top[key]) == json!(true)),
                    )
                })
                .collect();
            self.clean.insert(key.into(), Value::Object(parts));
        }
    }

    fn review_rules(&mut self) {
        let (groups, rules, problem) = Rows::review_rules(&self.raw);
        self.clean.insert("groups".into(), groups);
        self.clean.insert("rules".into(), rules);
        if let Some(problem) = problem {
            self.errors.insert(problem.field, json!(problem.text));
        }
    }

    fn maintenance(&mut self, top: &Value) {
        for key in ["update_check_interval", "merged_keep", "keep_logs_days"] {
            self.top_number(key, top);
        }
        let branch = self.text("update_branch");
        self.check("update_branch", &json!(branch));
    }

    fn finish_repos(&mut self) {
        let repos = self.repos();
        self.clean.remove("github_host");
        self.clean.remove("me");
        if repos.is_empty() {
            self.errors
                .insert("repos".into(), json!("add at least one repo"));
        }
        self.clean.insert("repos".into(), json!(repos));
    }
}

pub(crate) fn creatable(path: &str) -> bool {
    let mut at = ConfigFile::expand(path);
    while !at.exists() {
        match at.parent() {
            Some(parent) => at = parent.to_path_buf(),
            None => return false,
        }
    }
    at.is_dir() && std::fs::metadata(&at).is_ok_and(|meta| !meta.permissions().readonly())
}

fn reference_problem(
    refs: &[String],
    git: Option<&dyn Git>,
    jira_site: &str,
    board: Option<&dyn TicketBoard>,
) -> Option<String> {
    let unreadable: Vec<String> = refs
        .iter()
        .filter_map(|path| {
            let why = if confluence::is_url(path) {
                if let Some(board) = board {
                    RefConfluence::fetch(path, jira_site, &Ok(board)).err()?
                } else {
                    RefConfluence::check_address(path, jira_site).err()?
                }
            } else {
                Kind::at(&ConfigFile::expand(path).to_string_lossy(), git).err()?
            };
            Some(format!("{path}: {why}"))
        })
        .collect();
    if !unreadable.is_empty() {
        return Some(unreadable.join("; "));
    }
    let real: Vec<String> = refs
        .iter()
        .map(|path| {
            if confluence::is_url(path) {
                path.trim().trim_end_matches('/').to_string()
            } else {
                prw_types::hostpath::HostPath::canonical(&ConfigFile::expand(path))
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }
        })
        .collect();
    let twice: Vec<&str> = refs
        .iter()
        .enumerate()
        .filter(|(i, _)| real[..*i].contains(&real[*i]))
        .map(|(_, p)| p.as_str())
        .collect();
    (!twice.is_empty()).then(|| format!("listed twice: {}", twice.join(", ")))
}

pub fn validate(
    raw: &Value,
    git: Option<&dyn Git>,
    account: Option<Result<&dyn GitHost, &str>>,
) -> (Errors, Value) {
    validate_with_board(raw, git, account, None)
}

pub fn validate_with_board(
    raw: &Value,
    git: Option<&dyn Git>,
    account: Option<Result<&dyn GitHost, &str>>,
    board: Option<&dyn TicketBoard>,
) -> (Errors, Value) {
    match account {
        Some(account) => {
            let (asked, clean) = asked_with_board(raw, git, account, board);
            (asked.errors, clean)
        }
        None => shape(raw, git, board),
    }
}

pub fn asked(
    raw: &Value,
    git: Option<&dyn Git>,
    account: Result<&dyn GitHost, &str>,
) -> (github::Asked, Value) {
    asked_with_board(raw, git, account, None)
}

pub fn asked_with_board(
    raw: &Value,
    git: Option<&dyn Git>,
    account: Result<&dyn GitHost, &str>,
    board: Option<&dyn TicketBoard>,
) -> (github::Asked, Value) {
    let (errors, clean) = shape(raw, git, board);
    let asked = if errors.is_empty() {
        GithubChecks::of(account).checks(&clean)
    } else {
        github::Asked {
            errors,
            notes: Map::new(),
        }
    };
    (asked, clean)
}

fn shape(raw: &Value, git: Option<&dyn Git>, board: Option<&dyn TicketBoard>) -> (Errors, Value) {
    let mut form = Form::of(raw);
    let top = form.top.clone();
    form.general(&top);
    form.jira_and_refs(git, board);
    form.approval_skip_checks();
    form.review_settings(&top);
    form.switches(&top);
    form.review_rules();
    form.hours(&top);
    form.top_number("after_hours_interval", &top);
    form.blocks();
    form.maintenance(&top);
    form.finish_repos();
    (form.errors, Value::Object(form.clean))
}
