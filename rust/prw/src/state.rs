//! `prw state move | list | moves | forget`: the door, for any table.
use std::path::Path;

use prw_core::door::{self, Call, Moved};
use prw_core::table::Registry;
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{clock, paths, store};

use crate::flowwords;
use serde_json::json;

const MOVE: &str = "usage: prw state move <table> <key> <event> --by <you|app|check|session:id> [--version <n>] [--why <text>]";

pub fn run(state_dir: &Path, registry: &Registry, args: &Args, rest: &[&str]) -> Reply {
    if rest.first().is_some_and(|word| flowwords::answers(word)) {
        return flowwords::run(state_dir, registry, args, rest);
    }
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    match rest {
        ["move", tbl, key, event] => {
            let by = args.flag("--by").ok_or_else(|| usage(MOVE))?;
            let version = args
                .flag("--version")
                .map(|v| v.parse::<i64>().map_err(|_| usage("--version is a number")))
                .transpose()?;
            let call = Call {
                tbl,
                key,
                event,
                by,
                version,
                why: args.flag("--why"),
                job_kind: None,
            };
            let moved = door::move_key(&mut conn, registry, &call, clock::now())?;
            Ok(moved_answer(args, tbl, key, &moved))
        }
        ["move", ..] => Err(usage(MOVE)),
        ["list"] | ["list", _] => {
            let states = door::list(&conn, registry, rest.get(1).copied())?;
            Ok(if args.json() {
                wire::json(json!({"states": states}))
            } else {
                states
                    .iter()
                    .map(|s| {
                        let mut parked = if s.parked {
                            format!(" · PARKED: {}", s.why)
                        } else {
                            String::new()
                        };
                        if !s.waiting.is_empty() {
                            parked.push_str(&format!(" · {}", s.waiting));
                        }
                        format!(
                            "{} {}: {} v{} · {} · by {}{parked}\n",
                            s.tbl, s.key, s.word, s.version, s.owner, s.by
                        )
                    })
                    .collect()
            })
        }
        ["moves"] => {
            let since = match args.flag("--since") {
                None => 0,
                Some(day) => {
                    clock::parse(day).ok_or_else(|| usage("--since is a day, YYYY-MM-DD"))?
                }
            };
            let moves = door::moves(&conn, since)?;
            Ok(if args.json() {
                wire::json(json!({"moves": moves}))
            } else {
                moves
                    .iter()
                    .map(|m| {
                        let refused = if m.refused { " (refused)" } else { "" };
                        format!(
                            "{} {} {} {}: {} → {} by {}{refused}\n",
                            m.at, m.tbl, m.key, m.event, m.from, m.to, m.by
                        )
                    })
                    .collect()
            })
        }
        ["forget", tbl, key] => {
            let gone = door::forget(&mut conn, tbl, key)?;
            Ok(format!(
                "{tbl} {key}: {}\n",
                if gone { "forgotten" } else { "nothing kept" }
            ))
        }
        _ => Err(usage(
            "usage: prw state move | list [<table>] | moves [--since <day>] | forget <table> <key> | pictures | done | job | change | item | items",
        )),
    }
}

fn moved_answer(args: &Args, tbl: &str, key: &str, moved: &Moved) -> String {
    let (state, version, changed) = match moved {
        Moved::Moved { to, version, .. } => (to, version, true),
        Moved::Same { state, version } => (state, version, false),
    };
    if args.json() {
        wire::json(
            json!({"table": tbl, "key": key, "state": state, "key_version": version, "moved": changed}),
        )
    } else {
        format!(
            "{tbl} {key}: {state} v{version}{}\n",
            if changed { "" } else { " (unchanged)" }
        )
    }
}
