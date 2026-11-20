//! The review's verdict on your session's answer about one finding of your PR's private review (`prw review settle`):
//! the better fix wins, whoever proposed it, and each round must bring something new.
//!
//! ```text
//! prw review settle <repo> <pr> <id> agreed "<the fix in a few words>"
//! prw review settle <repo> <pr> <id> "not a problem" "<why>"
//! prw review settle <repo> <pr> <id> "left as is" "<what stays open>"
//! prw review settle <repo> <pr> <id> round|repeated "<the review's position>" "<your session's position>"
//! ```
//!
//! agreed: your session builds, tests and stages it; the review reads the staged change. "not a problem" and "left as
//! is" end the finding (a fallback taken is never fixed). round: no agreement yet. A repeated position, or the third
//! round of your session's answers (`prw_pr::debate`), sends the finding to you. A finding that went to you, or that
//! you marked on the card, takes no verdict.
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{keep, log};
use prw_pr::debate::Debate;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem, SAID};
use prw_pr::request::PullRequest;

/// A position or a why, in characters.
const LIMIT: usize = 300;
/// The states of a finding that still wait for the review's verdict.
const WAITING: [&str; 3] = ["open", "asked", "debating"];
/// The note of the positions one side took in earlier rounds (key: `<pr>/<item>/<side>`), each as `plain` reads it.
const HEARD: &str = "heard";

/// What each verdict takes, in order: the texts it names.
const VERDICTS: [(&str, &[&str]); 5] = [
    ("agreed", &["the fix in a few words"]),
    ("not a problem", &["why it is not a problem"]),
    ("left as is", &["what stays open"]),
    (
        "round",
        &["the review's position", "your session's position"],
    ),
    (
        "repeated",
        &["the review's position", "your session's position"],
    ),
];
const SIDES: [&str; 2] = ["review", "session"];

/// A session's verdict on a finding the review settled.
pub struct Settle;

impl Settle {
    /// A text on one line, cut at the limit.
    fn one_line(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(LIMIT)
            .collect()
    }

    /// A position as compared: its words, lower case, nothing else (a repeat in other spacing is a repeat).
    fn plain(text: &str) -> String {
        text.split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn heard(ctx: &Ctx, at: &str, side: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(HEARD, &format!("{at}/{side}"))?
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect())
    }

    /// Whether either side said a position again; every position of this round is kept for the next.
    fn said_again(ctx: &mut Ctx, at: &str, texts: &[String]) -> Result<bool, Failure> {
        let mut again = false;
        for (side, text) in SIDES.iter().zip(texts) {
            let mut before = Self::heard(ctx, at, side)?;
            let now = Self::plain(text);
            again |= before.contains(&now);
            before.push(now);
            keep::Keep::on(ctx.conn).note_put(
                HEARD,
                &format!("{at}/{side}"),
                &before.join("\n"),
            )?;
        }
        Ok(again)
    }

    fn waiting(ctx: &Ctx, key: &str, id: &str) -> Result<ItemRow, Failure> {
        let row = ItemRow::list(ctx, key)?
            .into_iter()
            .find(|row| row.item == id && row.kind == "finding")
            .ok_or_else(|| refused(format!("{key} has no finding {id}")))?;
        if row.state == "your_call" {
            let why = keep::Keep::on(ctx.conn)
                .note_get(SAID, &format!("{key}/{id}"))?
                .unwrap_or_default();
            return Err(refused(format!(
                "{id} went to you ({why}): you pick on the card"
            )));
        }
        if !WAITING.contains(&row.state.as_str()) {
            return Err(refused(format!(
                "{id} is {}: it takes no verdict",
                row.word
            )));
        }
        Ok(row)
    }

    /// The verdict `word` with its `texts` on the finding `id` of the PR `key`, given by the review session `session`.
    pub fn verdict(
        ctx: &mut Ctx,
        key: &str,
        session: &str,
        id: &str,
        word: &str,
        texts: &[&str],
    ) -> Result<String, Failure> {
        let (_, wants) = VERDICTS
            .iter()
            .find(|(name, _)| *name == word)
            .ok_or_else(|| {
                let names: Vec<&str> = VERDICTS.iter().map(|(name, _)| *name).collect();
                usage(format!("not a verdict: {word} ({})", names.join(", ")))
            })?;
        let texts: Vec<String> = texts.iter().map(|text| Self::one_line(text)).collect();
        if texts.len() != wants.len() || texts.iter().any(String::is_empty) {
            return Err(usage(format!("{word} takes {}", wants.join(" and "))));
        }
        let row = Self::waiting(ctx, key, id)?;
        let (by, job) = (
            Who::Session(session),
            PullRequest::load(ctx, key)?.into_kept().job,
        );
        let at = format!("{key}/{id}");
        Debate::of(key).read(ctx.conn, id)?;
        let ends = |ctx: &mut Ctx, event: ItemEvent| {
            PrItem::of(key, id).advance(ctx, event, by, &job)?;
            keep::Keep::on(ctx.conn).note_put(SAID, &at, &texts[0])
        };
        let said = match word {
            "agreed" => {
                ends(ctx, ItemEvent::Agree)?;
                format!("agreed: {}", texts[0])
            }
            "not a problem" => {
                ends(ctx, ItemEvent::NotRelevant)?;
                crate::wrongs::Wrongs(ctx).ended(key, id, word);
                format!("not a problem: {}", texts[0])
            }
            "left as is" => {
                ends(ctx, ItemEvent::Leave)?;
                crate::wrongs::Wrongs(ctx).ended(key, id, word);
                format!("left as is: {}", texts[0])
            }
            _ => {
                let again = Self::said_again(ctx, &at, &texts)? || word == "repeated";
                if again {
                    let why = "a position repeated";
                    Debate::of(key).to_you(ctx, id, why, by, &job)?;
                    format!("your call ({why}): it is yours now, answer it no more")
                } else {
                    if row.state != "debating" {
                        PrItem::of(key, id).advance(ctx, ItemEvent::Debate, by, &job)?;
                    }
                    "debating".to_string()
                }
            }
        };
        log::action(&format!("{key}: the review settled {id}: {said}"));
        Ok(format!("{key}: {id}: {said}\n"))
    }
}
