use prw_action::wire::{self, Args};
use prw_core::config::Settings;
use prw_core::log;
use prw_core::open::Target;
use prw_core::rotation::Rotation;
use prw_core::table::{Limit, StateDef, TableDef};
use prw_store::daily::Daily;
use prw_store::store;
use prw_types::failure::{usage, Reply};
use prw_types::{clock, paths};
use serde_json::{json, Value};

use crate::app::App;

pub struct Words<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl Words<'_> {
    pub fn version(&self) -> String {
        let (prw, schema) = (env!("CARGO_PKG_VERSION"), store::SCHEMA);
        if self.args.json() {
            wire::json(json!({"prw": prw, "schema": schema}))
        } else {
            format!("prw {prw}, schema {schema}\n")
        }
    }

    pub fn db(&self) -> Reply {
        let file = self.app.state_dir().db();
        let conn = self.app.open()?;
        let info = store::Info::of(&conn, &file).map_err(usage)?;
        Ok(if self.args.json() {
            wire::json(json!({
                "path": file, "journal_mode": info.journal_mode, "schema": info.schema, "size": info.size,
            }))
        } else {
            format!(
                "{}\n{} journal, schema {}, {} bytes\n",
                file.display(),
                info.journal_mode,
                info.schema,
                info.size
            )
        })
    }

    pub fn paths(&self) -> String {
        let state_dir = self.app.state_dir();
        let config = state_dir.config();
        if self.args.json() {
            let files: Vec<Value> = paths::ENTRIES
                .iter()
                .map(|e| json!({"path": e.path, "owner": e.owner, "lifetime": e.lifetime}))
                .collect();
            return wire::json(json!({"config": config, "state": state_dir, "files": files}));
        }
        format!("{}\n{}\n", config.display(), state_dir.display())
    }

    pub fn tables(&self) -> String {
        let moves = self.app.state_dir().log(log::STATE_MACHINE);
        let registry = self.app.registry();
        let settings = Settings::of(self.app.state_dir());
        if self.args.json() {
            let tables: Vec<Value> = registry
                .tables()
                .iter()
                .map(|table| Self::table_json(table, &settings))
                .collect();
            return wire::json(json!({"log": moves, "tables": tables}));
        }
        let mut out = String::new();
        for table in registry.tables() {
            out.push_str(table.name);
            out.push('\n');
            for state in &table.states {
                let limit = Self::limit_words(state, &settings);
                let end = if state.end { " · end" } else { "" };
                let state_line = format!(
                    "  {}: {} · {} · {limit}{end}\n",
                    state.id,
                    state.word,
                    state.owner.word()
                );
                out.push_str(&state_line);
                for row in table.next_from(state.id) {
                    let by: Vec<&str> = row.by.iter().map(|who| who.word()).collect();
                    let row_line = format!("    {} → {} ({})\n", row.event, row.to, by.join(", "));
                    out.push_str(&row_line);
                }
            }
        }
        let log_line = format!("Move log: {}\n", moves.display());
        out.push_str(&log_line);
        out
    }

    fn limit_words(state: &StateDef, settings: &Settings) -> String {
        match (state.limit, state.minutes(settings)) {
            (_, Some(minutes)) => format!("{minutes} min"),
            (Some(Limit::Wait(why)), None) => format!("waits: {why}"),
            (Some(Limit::Remind), None) => "reminds".into(),
            (Some(Limit::After { .. }) | None, None) => "no limit".into(),
        }
    }

    fn table_json(table: &TableDef, settings: &Settings) -> Value {
        let states: Vec<Value> = table
            .states
            .iter()
            .map(|s| json!({"id": s.id, "word": s.word, "owner": s.owner.word(), "limit": s.minutes(settings), "end": s.end}))
            .collect();
        let rows: Vec<Value> = table
            .rows
            .iter()
            .map(|r| json!({"from": r.from, "event": r.event, "to": r.to, "by": r.by.iter().map(|w| w.word()).collect::<Vec<_>>(), "drawn": r.drawn}))
            .collect();
        json!({"name": table.name, "states": states, "rows": rows})
    }

    pub fn rotate(&self) -> Reply {
        let state_dir = self.app.state_dir();
        let conn = store::open(&state_dir.db()).map_err(usage)?;
        let keep = Settings::of(state_dir).keep_logs_days();
        let rotated = Rotation::new(state_dir, keep, clock::now()).run();
        Daily::keep_spans(&conn, &rotated);
        rotated.reply(&format!(
            "logs rotate: {} archived, {} deleted",
            rotated.archived, rotated.deleted
        ))
    }

    pub fn spans(&self) -> Reply {
        let conn = store::open(&self.app.state_dir().db()).map_err(usage)?;
        let day: Value = serde_json::from_str(&Daily::kept_spans(&conn))
            .map_err(|why| usage(why.to_string()))?;
        Ok(wire::json(day))
    }

    pub fn open_log(&self, name: &str) -> Reply {
        if ![log::EVENTS, log::ACTIONS].contains(&name) {
            return Err(usage("usage: ticket-workflow logs open events|actions"));
        }
        let file = self.app.state_dir().log(name);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| usage(why.to_string()))?;
        }
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)
            .map_err(|why| usage(why.to_string()))?;
        Target(&file).open().map_err(usage)?;
        Ok(format!("{}\n", file.display()))
    }

    pub fn cards(&self) -> Reply {
        let conn = self.app.open()?;
        let cards =
            prw_cards::Status::of(self.app.state_dir(), &conn, self.app.registry()).public()?;
        Ok(if self.args.json() {
            wire::json(cards)
        } else {
            format!("{} cards\n", cards["cards"].as_array().map_or(0, Vec::len))
        })
    }

    fn ticket_group(out: &mut String, group: &Value) {
        let head: Vec<&str> = ["title", "count", "note"]
            .iter()
            .filter_map(|part| group[*part].as_str())
            .filter(|words| !words.is_empty())
            .collect();
        out.push_str(&head.join(" · "));
        out.push('\n');
        for row in group["rows"].as_array().into_iter().flatten() {
            let line = format!(
                "  {} {} · {}\n",
                row["key"].as_str().unwrap_or(""),
                row["status"].as_str().unwrap_or(""),
                row["title"].as_str().unwrap_or("")
            );
            out.push_str(&line);
        }
        for inner in group["sprints"].as_array().into_iter().flatten() {
            Self::ticket_group(out, inner);
        }
    }

    pub fn tickets(&self) -> Reply {
        let conn = self.app.open()?;
        let answer =
            prw_tickets::Tab::answer(self.app.state_dir(), &conn, self.app.adapters().board());
        if self.args.json() {
            return Ok(wire::json(answer));
        }
        let mut out = String::new();
        for group in answer["groups"].as_array().into_iter().flatten() {
            Self::ticket_group(&mut out, group);
        }
        if out.is_empty() {
            out.push_str(
                answer["note"]
                    .as_str()
                    .filter(|n| !n.is_empty())
                    .unwrap_or("No tickets read yet: the check reads Jira."),
            );
            out.push('\n');
        }
        Ok(out)
    }
}
