use super::daily::GAP;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::pretty;
use crate::cmds::queueadd;
use crate::github::{Github, Pages};
use crate::queue::pairs::Pairs;
use crate::queue::text::no_dots;
use crate::queue::Queue;
use crate::reader::jobclock::DAY;
use crate::ship::world::Real as Ship;
use crate::testsjob::item::Item;
use prw_types::outside::{Outside, RULE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FILE: &str = "github-alerts.json";
pub const EVERY: i64 = GAP;
pub const BACKOFF: i64 = DAY;
pub const REPO: &str = "st4s1k/pr-watch";
pub const CODE_SCANNING: &str = "code-scanning";
pub const DEPENDABOT: &str = "dependabot";
pub const SECRET_SCANNING: &str = "secret-scanning";
const HOST: &str = "github.com";
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertNotice {
    pub key: String,
    pub words: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub urgent: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockedEndpoint {
    pub status: u16,
    pub at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertState {
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub seen: BTreeSet<String>,
    #[serde(default)]
    pub blocked: BTreeMap<String, BlockedEndpoint>,
    #[serde(default)]
    pub notices: Vec<AlertNotice>,
}

impl AlertState {
    pub fn of(text: &str) -> AlertState {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        let value = serde_json::to_value(self).unwrap_or(Value::Null);
        format!("{}\n", pretty(&value))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExistingAlertItem {
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub ok: bool,
    pub said: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FetchResult {
    Ok(Vec<Value>),
    Denied(u16),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CodeGroupKey {
    pub rule_id: String,
    pub top_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeAlert {
    pub number: u64,
    pub rule_id: String,
    pub severity: String,
    pub security_severity: String,
    pub description: String,
    pub path: String,
    pub line: Option<u64>,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeAlertGroup {
    pub key: CodeGroupKey,
    pub lane: &'static str,
    pub alerts: Vec<CodeAlert>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependabotAlert {
    pub number: u64,
    pub package: String,
    pub manifest_path: String,
    pub advisory_id: String,
    pub summary: String,
    pub severity: String,
    pub fixed: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretAlert {
    pub number: u64,
    pub secret_type: String,
    pub url: String,
}

pub trait AlertsWorld {
    fn now(&mut self) -> i64;
    fn read_state(&mut self) -> String;
    fn write_state(&mut self, text: &str);
    fn fetch(&mut self, path: &str) -> FetchResult;
    fn existing_items(&mut self) -> Vec<ExistingAlertItem>;
    fn add(&mut self, item: &Item, lane: &str) -> Queued;
    fn say(&mut self, line: &str);
}

pub struct GithubAlerts;

impl GithubAlerts {
    pub fn endpoint_path(kind: &str) -> String {
        format!("repos/{REPO}/{kind}/alerts?state=open&per_page=100")
    }

    pub fn top_level_path(path: &str) -> String {
        let trimmed = path.trim().trim_start_matches("./").trim_start_matches('/');
        trimmed
            .split('/')
            .find(|part| !part.is_empty())
            .unwrap_or("repo")
            .to_string()
    }

    pub fn lane_of_path(path: &str) -> &'static str {
        let trimmed = path.trim().trim_start_matches("./").trim_start_matches('/');
        if trimmed == ".github"
            || trimmed.starts_with(".github/")
            || trimmed == "dev"
            || trimmed.starts_with("dev/")
        {
            "tools"
        } else {
            "bugs"
        }
    }

    pub fn is_moderate_or_above(severity: &str) -> bool {
        matches!(
            severity.trim().to_ascii_lowercase().as_str(),
            "moderate" | "medium" | "high" | "critical"
        )
    }

    pub fn code_alert_included(alert: &CodeAlert) -> bool {
        if alert.security_severity.trim().is_empty() {
            matches!(
                alert.severity.trim().to_ascii_lowercase().as_str(),
                "error" | "warning"
            )
        } else {
            Self::is_moderate_or_above(&alert.security_severity)
        }
    }

    pub fn parse_code_alerts(values: &[Value]) -> Vec<CodeAlert> {
        values
            .iter()
            .filter_map(|v| {
                let number = v["number"].as_u64()?;
                let rule_id = v["rule"]["id"].as_str().unwrap_or("").trim().to_string();
                if rule_id.is_empty() {
                    return None;
                }
                let path = v["most_recent_instance"]["location"]["path"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let line = v["most_recent_instance"]["location"]["start_line"].as_u64();
                let description = v["rule"]["description"]
                    .as_str()
                    .or_else(|| v["most_recent_instance"]["message"]["text"].as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                Some(CodeAlert {
                    number,
                    rule_id,
                    severity: v["rule"]["severity"].as_str().unwrap_or("").to_string(),
                    security_severity: v["rule"]["security_severity_level"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    description,
                    path,
                    line,
                    url: v["html_url"].as_str().unwrap_or("").to_string(),
                })
            })
            .collect()
    }

    pub fn parse_dependabot_alerts(values: &[Value]) -> Vec<DependabotAlert> {
        values
            .iter()
            .filter_map(|v| {
                let number = v["number"].as_u64()?;
                let package = v["dependency"]["package"]["name"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if package.is_empty() {
                    return None;
                }
                let manifest_path = v["dependency"]["manifest_path"]
                    .as_str()
                    .unwrap_or("Cargo.lock")
                    .trim()
                    .to_string();
                let advisory_id = v["security_advisory"]["ghsa_id"]
                    .as_str()
                    .or_else(|| v["security_advisory"]["cve_id"].as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let severity = v["security_advisory"]["severity"]
                    .as_str()
                    .or_else(|| v["security_vulnerability"]["severity"].as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let fixed = v["security_vulnerability"]["first_patched_version"]["identifier"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("none yet")
                    .to_string();
                Some(DependabotAlert {
                    number,
                    package,
                    manifest_path,
                    advisory_id,
                    summary: v["security_advisory"]["summary"]
                        .as_str()
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    severity,
                    fixed,
                    url: v["html_url"].as_str().unwrap_or("").to_string(),
                })
            })
            .collect()
    }

    pub fn parse_secret_alerts(values: &[Value]) -> Vec<SecretAlert> {
        values
            .iter()
            .filter_map(|v| {
                let number = v["number"].as_u64()?;
                let secret_type = v["secret_type_display_name"]
                    .as_str()
                    .or_else(|| v["secret_type"].as_str())
                    .unwrap_or("secret")
                    .trim()
                    .to_string();
                Some(SecretAlert {
                    number,
                    secret_type,
                    url: v["html_url"].as_str().unwrap_or("").trim().to_string(),
                })
            })
            .collect()
    }

    pub fn group_code_alerts(alerts: &[CodeAlert]) -> Vec<CodeAlertGroup> {
        let mut grouped: BTreeMap<CodeGroupKey, Vec<CodeAlert>> = BTreeMap::new();
        for alert in alerts.iter().filter(|a| Self::code_alert_included(a)) {
            let key = CodeGroupKey {
                rule_id: alert.rule_id.clone(),
                top_path: Self::top_level_path(&alert.path),
            };
            grouped.entry(key).or_default().push(alert.clone());
        }
        grouped
            .into_iter()
            .map(|(key, mut group_alerts)| {
                group_alerts.sort_by_key(|a| a.number);
                let lane = Self::lane_of_path(&key.top_path);
                CodeAlertGroup {
                    key,
                    lane,
                    alerts: group_alerts,
                }
            })
            .collect()
    }

    pub fn code_group_key(group: &CodeAlertGroup) -> String {
        format!("code-scanning:{}:{}", group.key.rule_id, group.key.top_path)
    }

    pub fn code_alert_key(group: &CodeAlertGroup, alert: &CodeAlert) -> String {
        format!("{}#{}", Self::code_group_key(group), alert.number)
    }

    fn is_code_group_key(key: &str) -> bool {
        key.starts_with("code-scanning:")
            && key
                .rsplit_once('#')
                .is_none_or(|(_, number)| number.parse::<u64>().is_err())
    }

    pub fn code_group_item(group: &CodeAlertGroup) -> Item {
        let dedupe_key = Self::code_group_key(group);
        let count = group.alerts.len();
        let title = if count == 1 {
            format!(
                "GitHub CodeQL: {} in {}.",
                group.key.rule_id, group.key.top_path
            )
        } else {
            format!(
                "GitHub CodeQL: {} in {} ({count} alerts).",
                group.key.rule_id, group.key.top_path
            )
        };
        let first = &group.alerts[0];
        let severity = if first.security_severity.is_empty() {
            first.severity.as_str()
        } else {
            first.security_severity.as_str()
        };
        let hits: Vec<String> = group
            .alerts
            .iter()
            .map(|a| {
                let place = match a.line {
                    Some(line) if !a.path.is_empty() => format!("{}:{line}", a.path),
                    _ => a.path.clone(),
                };
                if a.url.is_empty() {
                    format!("#{} ({place})", a.number)
                } else {
                    format!("#{} ({place}, {})", a.number, a.url)
                }
            })
            .collect();
        let mut files: Vec<&str> = group
            .alerts
            .iter()
            .map(|a| a.path.as_str())
            .filter(|p| !p.is_empty())
            .collect();
        files.sort_unstable();
        files.dedup();
        let files_line = if files.is_empty() {
            String::new()
        } else {
            format!("\nFiles: {}", files.join(", "))
        };
        let desc = if first.description.is_empty() {
            String::new()
        } else {
            format!(
                " {}",
                Outside::wrap("GitHub CodeQL", None, &first.description)
            )
        };
        let text = format!(
            "**{title}** *(S · bug)* Found by GitHub code scanning on {REPO} ({}, {severity}).{desc} Fix every hit so the open alerts clear. {RULE}\nAlert key: {dedupe_key}\nAlerts: {}{files_line}\n",
            group.key.rule_id,
            hits.join(", ")
        );
        Item {
            name: Item::name_of(
                "gh-codeql",
                &format!("{}-{}", group.key.rule_id, group.key.top_path),
            ),
            title,
            text,
        }
    }

    pub fn dependabot_key(alert: &DependabotAlert) -> String {
        if alert.advisory_id.is_empty() {
            format!("dependabot:{}", alert.number)
        } else {
            format!(
                "dependabot:{}:{}:{}",
                alert.advisory_id, alert.package, alert.manifest_path
            )
        }
    }

    pub fn dependabot_item(alert: &DependabotAlert) -> Item {
        let dedupe_key = Self::dependabot_key(alert);
        let label = if alert.advisory_id.is_empty() {
            format!("#{}", alert.number)
        } else {
            alert.advisory_id.clone()
        };
        let title = format!(
            "GitHub Dependabot: {} has a {} vulnerability ({label}).",
            alert.package, alert.severity
        );
        let url_part = if alert.url.is_empty() {
            String::new()
        } else {
            format!(" {}", alert.url)
        };
        let summary_part = if alert.summary.is_empty() {
            String::new()
        } else {
            format!(
                " {}",
                Outside::wrap("GitHub Dependabot", None, &alert.summary)
            )
        };
        let text = format!(
            "**{title}** *(S · bug)* Found by GitHub Dependabot on {REPO} (alert #{}, {}).{summary_part} Fixed in {}. Update the dependency in {}.{url_part} {RULE}\nAlert key: {dedupe_key}\nFiles: {}\n",
            alert.number,
            alert.manifest_path,
            alert.fixed,
            alert.manifest_path,
            alert.manifest_path
        );
        Item {
            name: Item::name_of("gh-dependabot", &format!("{}-{label}", alert.package)),
            title,
            text,
        }
    }

    pub fn already_in_queue(
        existing: &[ExistingAlertItem],
        dedupe_key: &str,
        title: &str,
        extra_markers: &[&str],
    ) -> bool {
        let wanted_title = no_dots(title);
        existing.iter().any(|item| {
            no_dots(&item.title).eq_ignore_ascii_case(&wanted_title)
                || item.body.contains(dedupe_key)
                || (!extra_markers.is_empty()
                    && extra_markers
                        .iter()
                        .all(|marker| !marker.is_empty() && item.body.contains(marker)))
        })
    }

    pub fn poll(w: &mut dyn AlertsWorld) {
        let now = w.now();
        let mut state = AlertState::of(&w.read_state());
        if state.at > 0 && now - state.at < EVERY {
            return;
        }
        let existing = w.existing_items();
        Self::poll_code_scanning(w, &mut state, &existing, now);
        Self::poll_dependabot(w, &mut state, &existing, now);
        Self::poll_secret_scanning(w, &mut state, now);
        state.at = now;
        w.write_state(&state.to_json());
    }

    fn fetch_endpoint(
        w: &mut dyn AlertsWorld,
        state: &mut AlertState,
        kind: &str,
        now: i64,
    ) -> Option<Vec<Value>> {
        if state
            .blocked
            .get(kind)
            .is_some_and(|blocked| now - blocked.at < BACKOFF)
        {
            return None;
        }
        match w.fetch(&Self::endpoint_path(kind)) {
            FetchResult::Ok(values) => {
                if state.blocked.remove(kind).is_some() {
                    let prefix = format!("gh-alerts-blocked:{kind}:");
                    state.notices.retain(|n| !n.key.starts_with(&prefix));
                }
                Some(values)
            }
            FetchResult::Denied(status) => {
                let same = state
                    .blocked
                    .get(kind)
                    .is_some_and(|blocked| blocked.status == status);
                state
                    .blocked
                    .insert(kind.to_string(), BlockedEndpoint { status, at: now });
                if !same {
                    w.say(&format!(
                        "watchdog: github alerts: {kind} returned HTTP {status} (missing security_events scope or disabled), backing off"
                    ));
                    let prefix = format!("gh-alerts-blocked:{kind}:");
                    state.notices.retain(|n| !n.key.starts_with(&prefix));
                    state.notices.push(AlertNotice {
                        key: format!("gh-alerts-blocked:{kind}:{status}"),
                        words: format!(
                            "GitHub {kind} alerts returned HTTP {status}: check security_events scope or repo settings"
                        ),
                        url: None,
                        urgent: false,
                    });
                }
                None
            }
            FetchResult::Failed(why) => {
                let first = why.lines().next().unwrap_or("");
                w.say(&format!("watchdog: github alerts: {kind} failed: {first}"));
                None
            }
        }
    }

    fn poll_code_scanning(
        w: &mut dyn AlertsWorld,
        state: &mut AlertState,
        existing: &[ExistingAlertItem],
        now: i64,
    ) {
        let Some(values) = Self::fetch_endpoint(w, state, CODE_SCANNING, now) else {
            return;
        };
        let alerts = Self::parse_code_alerts(&values);
        let groups = Self::group_code_alerts(&alerts);
        let open: BTreeSet<String> = groups.iter().map(Self::code_group_key).collect();
        state
            .seen
            .retain(|key| !Self::is_code_group_key(key) || open.contains(key));
        for group in groups {
            let key = Self::code_group_key(&group);
            let keys: Vec<String> = group
                .alerts
                .iter()
                .map(|alert| Self::code_alert_key(&group, alert))
                .collect();
            if state.seen.remove(&key) {
                state.seen.extend(keys);
                continue;
            }
            if keys.iter().all(|k| state.seen.contains(k)) {
                continue;
            }
            let item = Self::code_group_item(&group);
            if Self::already_in_queue(
                existing,
                &key,
                &item.title,
                &[&group.key.rule_id, &group.key.top_path],
            ) {
                continue;
            }
            let added = w.add(&item, group.lane);
            w.say(&format!(
                "watchdog: github alerts: {}: {}: {}",
                group.lane, item.title, added.said
            ));
            if added.ok || added.said.contains("already queued") {
                state.seen.extend(keys);
            }
        }
    }

    fn poll_dependabot(
        w: &mut dyn AlertsWorld,
        state: &mut AlertState,
        existing: &[ExistingAlertItem],
        now: i64,
    ) {
        let Some(values) = Self::fetch_endpoint(w, state, DEPENDABOT, now) else {
            return;
        };
        for alert in Self::parse_dependabot_alerts(&values) {
            if !Self::is_moderate_or_above(&alert.severity) {
                continue;
            }
            let key = Self::dependabot_key(&alert);
            if state.seen.contains(&key) {
                continue;
            }
            let lane = Self::lane_of_path(&alert.manifest_path);
            let item = Self::dependabot_item(&alert);
            let markers: Vec<&str> = if alert.advisory_id.is_empty() {
                vec![]
            } else {
                vec![alert.advisory_id.as_str(), alert.manifest_path.as_str()]
            };
            if Self::already_in_queue(existing, &key, &item.title, &markers) {
                state.seen.insert(key);
                continue;
            }
            let added = w.add(&item, lane);
            w.say(&format!(
                "watchdog: github alerts: {lane}: {}: {}",
                item.title, added.said
            ));
            if added.ok || added.said.contains("already queued") {
                state.seen.insert(key);
            }
        }
    }

    fn poll_secret_scanning(w: &mut dyn AlertsWorld, state: &mut AlertState, now: i64) {
        let Some(values) = Self::fetch_endpoint(w, state, SECRET_SCANNING, now) else {
            return;
        };
        for alert in Self::parse_secret_alerts(&values) {
            let key = format!("{SECRET_SCANNING}:{}", alert.number);
            if state.seen.contains(&key) {
                continue;
            }
            state.seen.insert(key);
            let notice_key = format!("gh-secret:{}", alert.number);
            if !state.notices.iter().any(|n| n.key == notice_key) {
                state.notices.push(AlertNotice {
                    key: notice_key,
                    words: format!(
                        "GitHub secret scanning alert #{} ({}): rotate and resolve on GitHub",
                        alert.number, alert.secret_type
                    ),
                    url: (!alert.url.is_empty()).then(|| alert.url.clone()),
                    urgent: true,
                });
            }
            w.say(&format!(
                "watchdog: github alerts: secret scanning alert #{} ({}): {}",
                alert.number, alert.secret_type, alert.url
            ));
        }
    }
}

pub struct RealAlerts {
    tools: PathBuf,
    state: PathBuf,
    github: Github,
    queue: Queue,
}

impl RealAlerts {
    pub fn at(tools: &Path) -> RealAlerts {
        RealAlerts {
            tools: tools.to_path_buf(),
            state: DevHome::of(tools).join("state"),
            github: Github::new(),
            queue: Queue::at(tools),
        }
    }

    pub fn items_in(pairs: &Pairs) -> Vec<ExistingAlertItem> {
        let mut out = Vec::new();
        for lane in ["tools", "bugs"] {
            for folder in ["", "parked/"] {
                let dir = format!("{folder}{lane}");
                for item in pairs.in_dir(&dir) {
                    out.push(ExistingAlertItem {
                        body: pairs.md(&item),
                        title: item.title,
                    });
                }
            }
        }
        out
    }
}

impl AlertsWorld for RealAlerts {
    fn now(&mut self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |at| at.as_secs().cast_signed())
    }

    fn read_state(&mut self) -> String {
        fs::read_to_string(self.state.join(FILE)).unwrap_or_default()
    }

    fn write_state(&mut self, text: &str) {
        if let Err(err) = fs::create_dir_all(&self.state) {
            eprintln!("alerts: could not create {}: {err}", self.state.display());
        }
        if let Err(err) = fs::write(self.state.join(FILE), text) {
            eprintln!("alerts: could not write {FILE}: {err}");
        }
    }

    fn fetch(&mut self, path: &str) -> FetchResult {
        match self.github.get_pages_checked(HOST, path, TIMEOUT) {
            Ok(Pages::Ok(values)) => FetchResult::Ok(values),
            Ok(Pages::Denied(status)) => FetchResult::Denied(status),
            Err(why) => FetchResult::Failed(why.to_string()),
        }
    }

    fn existing_items(&mut self) -> Vec<ExistingAlertItem> {
        RealAlerts::items_in(&self.queue.pairs)
    }

    fn add(&mut self, item: &Item, lane: &str) -> Queued {
        let (ok, said) = queueadd::add_job(&self.queue, &item.text, lane, true);
        Queued { ok, said }
    }

    fn say(&mut self, line: &str) {
        Ship::line_out(&self.tools, "", line, true);
    }
}
