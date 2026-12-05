use super::logs::Row;
use super::World;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
struct Mine {
    total: f64,
    workflows: BTreeMap<String, f64>,
    agents: BTreeMap<String, f64>,
}

pub struct Biggest;

impl Biggest {
    fn said(v: &Value) -> Option<String> {
        match v {
            Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
            Value::Object(o) => Biggest::said(
                o.get("customTitle")
                    .filter(|t| !t.is_null())
                    .or_else(|| o.get("title"))
                    .unwrap_or(&Value::Null),
            ),
            _ => None,
        }
    }

    fn title_of(folder: &str, sid: &str) -> Option<String> {
        if let Ok(file) = std::fs::read_to_string(format!("{folder}/{sid}/custom-title.json")) {
            let title = match serde_json::from_str::<Value>(&file) {
                Ok(v) => Biggest::said(&v),
                Err(_) => Biggest::said(&Value::String(file)),
            };
            if title.is_some() {
                return title;
            }
        }
        let log = std::fs::read_to_string(format!("{folder}/{sid}.jsonl")).unwrap_or_default();
        let mut title = None;
        for line in log.lines().filter(|l| l.contains("custom-title")) {
            let Ok(rec) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if rec["type"] == "custom-title" {
                title = Biggest::said(
                    rec.get("customTitle")
                        .filter(|t| !t.is_null())
                        .or_else(|| rec.get("title"))
                        .unwrap_or(&Value::Null),
                )
                .or(title);
            }
        }
        title
    }

    fn who(w: &World, project: &str) -> String {
        let home = w
            .claude
            .parent()
            .map(|h| {
                h.to_string_lossy()
                    .replace(|c: char| !c.is_ascii_alphanumeric(), "-")
                    + "-"
            })
            .unwrap_or_default();
        let from_home = if home.len() > 1 {
            project.replace(&home, "~/")
        } else {
            project.to_string()
        };
        let name: String = from_home.replace('-', "/").chars().take(40).collect();
        format!("{name} session")
    }

    fn plural(n: usize, one: &str, many: &str) -> String {
        format!("{n} {}", if n == 1 { one } else { many })
    }

    pub fn lines(w: &World, rows: &[Row], top: usize) -> Vec<String> {
        let root = w.projects().to_string_lossy().to_string();
        let mut by: BTreeMap<String, (String, String, Mine)> = BTreeMap::new();
        for r in rows {
            let rel: Vec<&str> = r
                .path
                .get(root.len() + 1..)
                .unwrap_or("")
                .split('/')
                .collect();
            if rel.len() < 2 {
                continue;
            }
            let sid = rel[1].strip_suffix(".jsonl").unwrap_or(rel[1]);
            let m = by.entry(format!("{}/{sid}", rel[0])).or_insert_with(|| {
                (
                    format!("{root}/{}", rel[0]),
                    sid.to_string(),
                    Mine::default(),
                )
            });
            m.2.total += r.units;
            if rel.len() <= 2 {
                continue;
            }
            match rel.iter().position(|p| *p == "workflows") {
                Some(at) => {
                    *m.2.workflows
                        .entry(rel.get(at + 1).unwrap_or(&"").to_string())
                        .or_default() += r.units;
                }
                None => *m.2.agents.entry(r.path.clone()).or_default() += r.units,
            }
        }
        let mut list: Vec<(String, String, Mine)> = by.into_values().collect();
        list.sort_by(|a, b| b.2.total.total_cmp(&a.2.total));
        list.iter()
            .take(top)
            .map(|(folder, sid, m)| {
                let project = folder.rsplit('/').next().unwrap_or("");
                let name =
                    Biggest::title_of(folder, sid).unwrap_or_else(|| Biggest::who(w, project));
                let mut parts = vec![name];
                if !m.workflows.is_empty() {
                    parts.push(format!(
                        "{:.1} M in {}",
                        m.workflows.values().sum::<f64>() / 1e6,
                        Biggest::plural(m.workflows.len(), "workflow", "workflows")
                    ));
                }
                if !m.agents.is_empty() {
                    parts.push(format!(
                        "{:.1} M in {}",
                        m.agents.values().sum::<f64>() / 1e6,
                        Biggest::plural(m.agents.len(), "agent", "agents")
                    ));
                }
                format!("  {:>6.1} M  {}", m.total / 1e6, parts.join(" · "))
            })
            .collect()
    }
}
