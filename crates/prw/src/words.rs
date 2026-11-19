//! The small words: version, db, paths, tables, logs rotate and open, cards and tickets.

use prw_core::config::Settings;
use prw_core::log::{self, Logs};
use prw_core::table::{Limit, StateDef, TableDef};
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{clock, open, paths, store};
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

    /// The config file, then the state folder, one per line.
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
            out.push_str(&format!("{}\n", table.name));
            for state in &table.states {
                let limit = Self::limit_words(state, &settings);
                let end = if state.end { " · end" } else { "" };
                out.push_str(&format!(
                    "  {}: {} · {} · {limit}{end}\n",
                    state.id,
                    state.word,
                    state.owner.word()
                ));
                for row in table.next_from(state.id) {
                    let by: Vec<&str> = row.by.iter().map(|who| who.word()).collect();
                    out.push_str(&format!(
                        "    {} → {} ({})\n",
                        row.event,
                        row.to,
                        by.join(", ")
                    ));
                }
            }
        }
        out.push_str(&format!("Move log: {}\n", moves.display()));
        out
    }

    /// A state's limit as one phrase: its minutes, "reminds", "waits: <reason>", or none for an end.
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
        let rotated = Logs::new(state_dir)
            .rotate(Settings::of(state_dir).keep_logs_days(), clock::now())
            .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
        let line = format!(
            "logs rotate: {} archived, {} deleted",
            rotated.archived, rotated.deleted
        );
        log::action(&line);
        Ok(format!("{line}\n"))
    }

    /// `prw logs open events|actions`.
    pub fn open_log(&self, name: &str) -> Reply {
        if ![log::EVENTS, log::ACTIONS].contains(&name) {
            return Err(usage("usage: prw logs open events|actions"));
        }
        let file = self.app.state_dir().log(name);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file);
        open::path(&file).map_err(usage)?;
        Ok(format!("{}\n", file.display()))
    }

    /// `prw cards --json`: the cards of the PRs prw keeps, versioned, for tools outside PR Watch.
    pub fn cards(&self) -> Reply {
        let conn = self.app.open()?;
        let cards = prw_cards::public(self.app.state_dir(), &conn, self.app.registry())?;
        Ok(if self.args.json() {
            wire::json(cards)
        } else {
            format!("{} cards\n", cards["cards"].as_array().map_or(0, Vec::len))
        })
    }

    /// `prw tickets [--json]`: My tickets as the tab draws them, from the kept read of Jira. What reads Jira is the
    /// check.
    pub fn tickets(&self) -> Reply {
        let conn = self.app.open()?;
        let answer = prw_tickets::Tab::answer(self.app.state_dir(), &conn);
        if self.args.json() {
            return Ok(wire::json(answer));
        }
        let mut out = String::new();
        for group in answer["groups"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "{} · {}\n",
                group["title"].as_str().unwrap_or(""),
                group["note"].as_str().unwrap_or("")
            ));
            for row in group["rows"].as_array().into_iter().flatten() {
                out.push_str(&format!(
                    "  {} {} · {}\n",
                    row["key"].as_str().unwrap_or(""),
                    row["status"].as_str().unwrap_or(""),
                    row["title"].as_str().unwrap_or("")
                ));
            }
        }
        if out.is_empty() {
            out.push_str(&format!(
                "{}\n",
                answer["note"]
                    .as_str()
                    .filter(|n| !n.is_empty())
                    .unwrap_or("No tickets read yet: the check reads Jira.")
            ));
        }
        Ok(out)
    }
}
