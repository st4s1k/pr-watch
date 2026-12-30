use std::collections::{HashMap, HashSet};

use prw_answers::myprs::MyPrs;
use prw_answers::reviews::Bands;
use prw_answers::slack::{MentionsAnswer, SlackMention, SlackThread};
use prw_core::config::Settings;
use prw_core::slack::Slack;
use prw_core::tokens::TokenPlace;
use prw_slack::kept::{Kept, LinkedThread};
use prw_store::store::Db;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

const MAX_INBOX: usize = 100;

pub struct SlackSlice;

impl SlackSlice {
    pub fn poll_round(
        conn: &Db,
        settings: &Settings,
        slack: Option<&dyn Slack>,
        now: i64,
    ) -> prw_pr::check::JiraStep {
        let cfg = settings.slack();
        if !cfg.on {
            return prw_pr::check::JiraStep::skipped("off");
        }
        let Some(slack) = slack else {
            return prw_pr::check::JiraStep::skipped("not wired");
        };
        if let Ok(Some(last)) = Kept::on(conn).last_read_at() {
            let interval = i64::try_from(cfg.interval).unwrap_or(300);
            if now - last < interval {
                return prw_pr::check::JiraStep::skipped("waiting for interval");
            }
        }
        let started = prw_types::clock::begin();
        let watch = prw_slack::watch::Watch::new(cfg.channels);
        let round = prw_slack::reads::Reads::run(slack, conn, &watch, now);
        let seconds = started.elapsed().as_secs_f64();
        let mut lines: Vec<prw_pr::check::Said> = round
            .skipped
            .iter()
            .map(|skip| (format!("{}: {}", skip.channel, skip.line), true))
            .collect();
        match round.stopped {
            Some(prw_core::slack::Fail::NoToken(line)) => prw_pr::check::JiraStep {
                state: "skipped",
                summary: line,
                lines,
                seconds,
            },
            Some(fail) => {
                lines.push((fail.to_string(), true));
                prw_pr::check::JiraStep {
                    state: "failed",
                    summary: fail.to_string(),
                    lines,
                    seconds,
                }
            }
            None => prw_pr::check::JiraStep {
                state: "done",
                summary: format!("{} channels, {} messages", round.read, round.kept),
                lines,
                seconds,
            },
        }
    }

    pub fn read(state_dir: &StateDir, conn: &Db, slack: Option<&dyn Slack>) -> MentionsAnswer {
        let cfg = Settings::of(state_dir).slack();
        let has_token = slack.is_some_and(|client| client.token_place() != TokenPlace::None);
        let enabled = cfg.on || has_token;
        if !enabled {
            return MentionsAnswer::default();
        }
        let kept = Kept::on(conn);
        let unread = kept.unread_count().unwrap_or_else(|why| {
            tracing::warn!(%why, "could not count unread Slack messages");
            0
        });
        let items = kept
            .inbox(MAX_INBOX)
            .unwrap_or_else(|why| {
                tracing::warn!(%why, "could not read Slack inbox");
                Vec::new()
            })
            .into_iter()
            .map(|m| SlackMention {
                channel: m.channel,
                channel_name: m.channel_name,
                channel_kind: m.channel_kind,
                ts: m.ts,
                user: m.user,
                text: m.text,
                link: m.link,
                mention: m.mention,
                unread: m.unread,
                at: m.at,
            })
            .collect();
        MentionsAnswer {
            enabled,
            unread,
            items,
        }
    }

    pub fn attach_all(conn: &Db, my_prs: &mut MyPrs, bands: &mut Bands) {
        let by_key = Kept::on(conn).all_linked().unwrap_or_else(|why| {
            tracing::warn!(%why, "could not read linked Slack threads");
            HashMap::new()
        });
        if by_key.is_empty() {
            return;
        }
        for card in &mut my_prs.band.cards {
            let mut tickets = Vec::new();
            if let Some(ticket) = card.ticket.as_ref().filter(|t| !t.is_empty()) {
                tickets.push(ticket.clone());
            }
            if let Some(claim) = card.ticket_claim.as_ref().filter(|c| !c.key.is_empty()) {
                if !tickets.contains(&claim.key) {
                    tickets.push(claim.key.clone());
                }
            }
            let pr_target = Repo::pull_of(&card.url).map_or_else(
                || card.key.clone(),
                |(repo, num)| prw_core::named::Named::pull_target(&repo, num),
            );
            card.slack_threads = Self::collect_threads(&by_key, &pr_target, &tickets);
        }
        for section in &mut bands.bands {
            for row in &mut section.rows {
                let pr_target = Repo::pull_of(&row.url).map_or_else(
                    || row.key.clone(),
                    |(repo, num)| prw_core::named::Named::pull_target(&repo, num),
                );
                if let Some(card) = row.card.as_mut() {
                    card.slack_threads = Self::collect_threads(&by_key, &pr_target, &[]);
                }
            }
        }
    }

    fn collect_threads(
        by_key: &HashMap<(String, String), Vec<LinkedThread>>,
        pr_target: &str,
        tickets: &[String],
    ) -> Vec<SlackThread> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut push_from = |kind: &str, target: &str| {
            if let Some(list) = by_key.get(&(kind.to_string(), target.to_string())) {
                for item in list {
                    if seen.insert((item.channel.clone(), item.thread.clone())) {
                        out.push(item.clone());
                    }
                }
            }
        };
        push_from("pr", pr_target);
        for ticket in tickets {
            if !ticket.trim().is_empty() {
                push_from("ticket", ticket);
            }
        }
        out.sort_by(|a, b| prw_core::slack::SlackTs::compare(&b.ts, &a.ts));
        out.into_iter().map(Self::thread_answer).collect()
    }

    fn thread_answer(t: LinkedThread) -> SlackThread {
        SlackThread {
            channel: t.channel,
            channel_name: t.channel_name,
            ts: t.ts,
            thread: t.thread,
            user: t.user,
            text: t.text,
            replies: t.replies,
            link: t.link,
            at: t.at,
        }
    }
}
