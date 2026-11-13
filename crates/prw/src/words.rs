//! The small words: version, db, paths, tables, logs rotate, daily.

use prw_core::config::Settings;
use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;
use prw_core::table::TableDef;
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{clock, paths, store};
use serde_json::{json, Value};

use crate::app::App;

pub fn version(args: &Args) -> String {
    let (prw, schema) = (env!("CARGO_PKG_VERSION"), store::SCHEMA);
    if args.json() {
        wire::json(json!({"prw": prw, "schema": schema}))
    } else {
        format!("prw {prw}, schema {schema}\n")
    }
}

pub fn db(app: &App, args: &Args) -> Reply {
    let file = app.state_dir().db();
    let conn = app.open()?;
    let info = store::info(&conn, &file).map_err(usage)?;
    Ok(if args.json() {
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
pub fn paths(state_dir: &StateDir, args: &Args) -> String {
    let config = state_dir.config();
    if args.json() {
        let files: Vec<Value> = paths::ENTRIES
            .iter()
            .map(|e| json!({"path": e.path, "owner": e.owner, "lifetime": e.lifetime}))
            .collect();
        return wire::json(json!({"config": config, "state": state_dir, "files": files}));
    }
    format!("{}\n{}\n", config.display(), state_dir.display())
}

pub fn tables(app: &App, args: &Args) -> String {
    let moves = app.state_dir().log(log::STATE_MACHINE);
    let registry = app.registry();
    if args.json() {
        let tables: Vec<Value> = registry.tables().iter().map(table_json).collect();
        return wire::json(json!({"log": moves, "tables": tables}));
    }
    let mut out = String::new();
    for table in registry.tables() {
        out.push_str(&format!("{}\n", table.name));
        for state in &table.states {
            let limit = state
                .limit
                .map_or("no limit".into(), |m| format!("{m} min"));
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

fn table_json(table: &TableDef) -> Value {
    let states: Vec<Value> = table
        .states
        .iter()
        .map(|s| json!({"id": s.id, "word": s.word, "owner": s.owner.word(), "limit": s.limit, "end": s.end}))
        .collect();
    let rows: Vec<Value> = table
        .rows
        .iter()
        .map(|r| json!({"from": r.from, "event": r.event, "to": r.to, "by": r.by.iter().map(|w| w.word()).collect::<Vec<_>>(), "drawn": r.drawn}))
        .collect();
    json!({"name": table.name, "states": states, "rows": rows})
}

pub fn rotate(state_dir: &StateDir) -> Reply {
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
