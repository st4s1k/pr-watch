//! The words of a PR's flow: `prw state pictures | done | job | change | item | items`. The call is parsed in
//! prw-core (`Flow`); here they print the answer; what they do is in prw-pr.
use std::io::Read;

use prw_core::action::{Flow, Parsed};
use prw_core::door::Moved;
use prw_core::wire::{self, usage, Args, Reply};
use prw_pr::engine::Answer;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::job;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_pr::request::PullRequest;
use serde_json::{json, Value};

use crate::app::App;

const ITEM: &str = "usage: prw state item <pr> <item> <event> --by <you|app|session:id> [--job <id>] [--kind <kind>]";

/// Do one word of a PR's flow. A call in a wrong shape says its line once the db is open.
pub fn run(app: &App, args: &Args, said: Parsed<Flow>) -> Reply {
    let mut conn = app.open()?;
    let mut ctx = app.ctx(&mut conn);
    match said? {
        Flow::Pictures => {
            let found = Pictures::of(&read_pictures()?).apply(&mut ctx)?;
            Ok(answers_of(args, &found))
        }
        Flow::Done { key, outcome } => {
            let job = args
                .flag("--job")
                .ok_or_else(|| usage("usage: prw state done <key> <outcome> --job <id>"))?;
            let answer = PullRequest::done(&mut ctx, key, outcome, job)?;
            Ok(answer_of(args, &answer))
        }
        Flow::Job { key, id, verb } => {
            let by = args.flag("--by").unwrap_or("app");
            let reply = job::Reply::ask(&mut ctx, key, id, verb, by)?;
            Ok(if args.json() {
                wire::json(
                    json!({"key": key, "job": id, "answer": reply.word(), "why": reply.why()}),
                )
            } else {
                format!("{} {}\n", reply.word(), reply.why())
            })
        }
        Flow::Change(key) => {
            let answer = PullRequest::ask_change(
                &mut ctx,
                key,
                args.flag("--why").unwrap_or("a change was asked"),
            )?;
            Ok(answer_of(args, &answer))
        }
        Flow::Item { pr, item, event } => {
            let by = args.flag("--by").ok_or_else(|| usage(ITEM))?;
            let job = args.flag("--job").unwrap_or("");
            let moved = PrItem::of(pr, item)
                .of_kind(args.flag("--kind"))
                .say(&mut ctx, event, by, job)?;
            Ok(item_answer(args, pr, item, &moved))
        }
        Flow::Items(pr) => {
            let rows = ItemRow::list(&ctx, pr)?;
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
