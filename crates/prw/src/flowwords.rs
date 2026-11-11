//! The words of a PR's flow: `prw state pictures | done | job | change | item | items`. They parse the call and print
//! the answer; what they do is in prw-pr.
use std::io::Read;
use std::path::Path;

use prw_core::door::Moved;
use prw_core::table::Registry;
use prw_core::wire::{self, usage, Args, Reply};
use prw_core::{clock, paths, settings, store};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::items::PrItem;
use prw_pr::picture::Picture;
use prw_pr::{change, done, items, job, pictures};
use serde_json::{json, Value};

const USAGE: &str = "usage: prw state pictures | done <key> <outcome> --job <id> | job <key> <job> take|give | change <key> | item <pr> <item> <event> --by <who> | items <pr>";
const ITEM: &str = "usage: prw state item <pr> <item> <event> --by <you|app|session:id> [--job <id>] [--kind <kind>]";

/// True for the words this file answers.
pub fn answers(word: &str) -> bool {
    ["pictures", "done", "job", "change", "item", "items"].contains(&word)
}

pub fn run(state_dir: &Path, registry: &Registry, args: &Args, rest: &[&str]) -> Reply {
    let mut conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let mut ctx = Ctx {
        conn: &mut conn,
        reg: registry,
        now: clock::now(),
        auto_push: settings::auto_push(state_dir),
        auto_fix: settings::auto_fix(state_dir),
        auto_merge: settings::auto_merge(state_dir),
    };
    match rest {
        ["pictures"] => {
            let found = pictures::apply(&mut ctx, &read_pictures()?)?;
            Ok(answers_of(args, &found))
        }
        ["done", key, outcome] => {
            let job = args
                .flag("--job")
                .ok_or_else(|| usage("usage: prw state done <key> <outcome> --job <id>"))?;
            let answer = done::apply(&mut ctx, key, outcome, job)?;
            Ok(answer_of(args, &answer))
        }
        ["job", key, id, verb] => {
            let by = args.flag("--by").unwrap_or("app");
            let reply = job::ask(&mut ctx, key, id, verb, by)?;
            Ok(if args.json() {
                wire::json(
                    json!({"key": key, "job": id, "answer": reply.word(), "why": reply.why()}),
                )
            } else {
                format!("{} {}\n", reply.word(), reply.why())
            })
        }
        ["change", key] => {
            let answer = change::ask(
                &mut ctx,
                key,
                args.flag("--why").unwrap_or("a change was asked"),
            )?;
            Ok(answer_of(args, &answer))
        }
        ["item", pr, item, event] => {
            let by = args.flag("--by").ok_or_else(|| usage(ITEM))?;
            let job = args.flag("--job").unwrap_or("");
            let moved = PrItem::of(pr, item)
                .of_kind(args.flag("--kind"))
                .say(&mut ctx, event, by, job)?;
            Ok(item_answer(args, pr, item, &moved))
        }
        ["items", pr] => {
            let rows = items::list(&ctx, pr)?;
            Ok(if args.json() {
                wire::json(json!({"items": rows}))
            } else {
                rows.iter()
                    .map(|r| {
                        format!(
                            "{} {}: {} v{}{}\n",
                            r.item,
                            r.kind,
                            r.word,
                            r.version,
                            if r.parked {
                                format!(" · PARKED: {}", r.why)
                            } else {
                                String::new()
                            }
                        )
                    })
                    .collect()
            })
        }
        _ => Err(usage(USAGE)),
    }
}

fn read_pictures() -> Result<Vec<Picture>, wire::Failure> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|why| usage(format!("the pictures cannot be read: {why}")))?;
    let body: Value = serde_json::from_str(&text)
        .map_err(|why| usage(format!("the pictures are not JSON: {why}")))?;
    let list = body.get("pictures").unwrap_or(&body).clone();
    serde_json::from_value(list).map_err(|why| usage(format!("a picture is not whole: {why}")))
}

pub fn answers_of(args: &Args, found: &[Answer]) -> String {
    if args.json() {
        wire::json(json!({"pictures": found.iter().map(Answer::json).collect::<Vec<_>>()}))
    } else {
        found.iter().map(Answer::line).collect()
    }
}

fn answer_of(args: &Args, answer: &Answer) -> String {
    if args.json() {
        wire::json(answer.json())
    } else {
        answer.line()
    }
}

fn item_answer(args: &Args, pr: &str, item: &str, moved: &Moved) -> String {
    let (state, version, changed) = match moved {
        Moved::Moved { to, version, .. } => (to, version, true),
        Moved::Same { state, version } => (state, version, false),
    };
    if args.json() {
        wire::json(
            json!({"pr": pr, "item": item, "state": state, "item_version": version, "moved": changed}),
        )
    } else {
        format!(
            "{pr}/{item}: {state} v{version}{}\n",
            if changed { "" } else { " (unchanged)" }
        )
    }
}
