//! The small words: version, db, paths, tables, logs rotate, daily.
use std::path::Path;

use prw_core::table::{Registry, TableDef};
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{clock, door, log, paths, settings, store};
use serde_json::{json, Value};

pub fn version(args: &Args) -> String {
    let (prw, schema) = (env!("CARGO_PKG_VERSION"), store::SCHEMA);
    if args.json() {
        wire::json(json!({"prw": prw, "schema": schema}))
    } else {
        format!("prw {prw}, schema {schema}\n")
    }
}

pub fn db(state_dir: &Path, args: &Args) -> Reply {
    let file = paths::db(state_dir);
    let conn = store::open(&file).map_err(usage)?;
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
pub fn paths(state_dir: &Path, args: &Args) -> String {
    let config = paths::config(state_dir);
    if args.json() {
        let files: Vec<Value> = paths::ENTRIES
            .iter()
            .map(|e| json!({"path": e.path, "owner": e.owner, "lifetime": e.lifetime}))
            .collect();
        return wire::json(json!({"config": config, "state": state_dir, "files": files}));
    }
    format!("{}\n{}\n", config.display(), state_dir.display())
}

pub fn tables(state_dir: &Path, registry: &Registry, args: &Args) -> String {
    let moves = paths::log(state_dir, log::STATE_MACHINE);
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
        .map(|r| json!({"from": r.from, "event": r.event, "to": r.to, "by": r.by.iter().map(|w| w.word()).collect::<Vec<_>>()}))
        .collect();
    json!({"name": table.name, "states": states, "rows": rows})
}

pub fn rotate(state_dir: &Path) -> Reply {
    let rotated = log::rotate(state_dir, settings::keep_logs_days(state_dir), clock::now())
        .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
    let line = format!(
        "logs rotate: {} archived, {} deleted",
        rotated.archived, rotated.deleted
    );
    log::action(&line);
    Ok(format!("{line}\n"))
}

/// The daily step: the logs, then the keys whose end state is past the keep days.
pub fn daily(state_dir: &Path, registry: &Registry) -> Reply {
    let (now, keep) = (clock::now(), settings::keep_logs_days(state_dir));
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let forgotten = door::prune(&mut conn, registry, now, keep)?;
    let rotated = log::rotate(state_dir, keep, now)
        .map_err(|why| usage(format!("the logs cannot be rotated: {why}")))?;
    let line = format!(
        "daily: {} logs archived, {} archives deleted, {forgotten} keys forgotten",
        rotated.archived, rotated.deleted
    );
    log::action(&line);
    Ok(format!("{line}\n"))
}
