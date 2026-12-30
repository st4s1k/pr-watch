use prw_core::slack::{Channel, Fail, Message, Slack, SlackTs};
use prw_store::store::Db;

use crate::kept::{Cursor, Kept};
use crate::watch::Watch;

pub const FIRST_BACK: i64 = 7 * 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub channel: String,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Round {
    pub read: usize,
    pub kept: usize,
    pub skipped: Vec<Skipped>,
    pub stopped: Option<Fail>,
}

impl Round {
    fn stopped(fail: Fail) -> Self {
        Self {
            stopped: Some(fail),
            ..Self::default()
        }
    }
}

struct RunCtx<'a> {
    slack: &'a dyn Slack,
    kept: Kept<'a>,
    me: &'a str,
    workspace_url: &'a str,
    fallback_oldest: &'a str,
    now: i64,
}

impl RunCtx<'_> {
    fn fill_links(&self, messages: &mut [Message]) {
        if self.workspace_url.is_empty() {
            return;
        }
        for msg in messages {
            if msg.link.is_empty() {
                msg.link =
                    SlackTs::permalink(self.workspace_url, &msg.channel, &msg.ts, &msg.thread);
            }
        }
    }
    fn read_channels(&self, all_channels: Vec<Channel>, watch: &Watch, round: &mut Round) -> bool {
        let mut matched = Vec::new();
        for ch in all_channels {
            if !watch.matches(&ch) {
                continue;
            }
            let existing = match self.kept.cursor(&ch.id) {
                Ok(cursor) => cursor,
                Err(why) => {
                    round.stopped = Some(Fail::Failed {
                        code: "store".into(),
                        line: why.to_string(),
                    });
                    return false;
                }
            };
            let order_key = existing.as_ref().map_or(i64::MIN, |c| c.read_at);
            matched.push((order_key, ch, existing));
        }
        matched.sort_by_key(|(order_key, _, _)| *order_key);
        for (_, ch, existing) in matched {
            let existing_ts = existing.as_ref().map(|c| c.ts.as_str()).unwrap_or_default();
            let oldest = if existing_ts.is_empty() {
                self.fallback_oldest
            } else {
                existing_ts
            };
            let cursor = Cursor {
                channel: ch.id.clone(),
                name: ch.name.clone(),
                kind: ch.kind.as_str().to_string(),
                ts: oldest.to_string(),
                read_at: self.now,
            };
            match self.slack.history(&ch.id, oldest) {
                Ok(mut messages) => {
                    self.fill_links(&mut messages);
                    match self
                        .kept
                        .save_batch(&cursor, &messages, self.me, false, self.now)
                    {
                        Ok(saved) => {
                            round.read += 1;
                            round.kept += saved;
                        }
                        Err(why) => {
                            round.stopped = Some(Fail::Failed {
                                code: "store".into(),
                                line: why.to_string(),
                            });
                            return false;
                        }
                    }
                }
                Err(fail) if stops_round(&fail) => {
                    round.stopped = Some(fail);
                    return false;
                }
                Err(fail) => {
                    round.skipped.push(Skipped {
                        channel: ch.id.clone(),
                        line: fail.to_string(),
                    });
                    if let Err(why) = self.kept.touch_read_at(&cursor) {
                        round.stopped = Some(Fail::Failed {
                            code: "store".into(),
                            line: why.to_string(),
                        });
                        return false;
                    }
                }
            }
        }
        true
    }

    fn read_mentions(&self, round: &mut Round) -> bool {
        let mention_existing = match self.kept.cursor(Kept::MENTIONS_CHANNEL) {
            Ok(cursor) => cursor,
            Err(why) => {
                round.stopped = Some(Fail::Failed {
                    code: "store".into(),
                    line: why.to_string(),
                });
                return false;
            }
        };
        let mention_oldest = mention_existing
            .as_ref()
            .map(|c| c.ts.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(self.fallback_oldest);
        let mention_cursor = Cursor {
            channel: Kept::MENTIONS_CHANNEL.to_string(),
            name: "mentions".into(),
            kind: "mentions".into(),
            ts: mention_oldest.to_string(),
            read_at: self.now,
        };
        let query = format!("<@{}>", self.me);
        match self.slack.search(&query, mention_oldest) {
            Ok(mut matches) => {
                self.fill_links(&mut matches);
                match self
                    .kept
                    .save_batch(&mention_cursor, &matches, self.me, true, self.now)
                {
                    Ok(saved) => {
                        round.kept += saved;
                        true
                    }
                    Err(why) => {
                        round.stopped = Some(Fail::Failed {
                            code: "store".into(),
                            line: why.to_string(),
                        });
                        false
                    }
                }
            }
            Err(fail) if stops_round(&fail) => {
                round.stopped = Some(fail);
                false
            }
            Err(fail) => {
                round.skipped.push(Skipped {
                    channel: Kept::MENTIONS_CHANNEL.to_string(),
                    line: fail.to_string(),
                });
                true
            }
        }
    }

    fn read_active_threads(&self, round: &mut Round) {
        let active = match self.kept.active_threads(self.now - FIRST_BACK) {
            Ok(active) => active,
            Err(why) => {
                round.stopped = Some(Fail::Failed {
                    code: "store".into(),
                    line: why.to_string(),
                });
                return;
            }
        };
        for thread in active {
            match self
                .slack
                .replies(&thread.channel, &thread.thread, &thread.latest_ts)
            {
                Ok(mut replies) => {
                    self.fill_links(&mut replies);
                    match self.kept.save_replies(&replies, self.me, self.now) {
                        Ok(saved) => round.kept += saved,
                        Err(why) => {
                            round.stopped = Some(Fail::Failed {
                                code: "store".into(),
                                line: why.to_string(),
                            });
                            return;
                        }
                    }
                }
                Err(fail) if stops_round(&fail) => {
                    round.stopped = Some(fail);
                    return;
                }
                Err(fail) => {
                    round.skipped.push(Skipped {
                        channel: thread.channel,
                        line: fail.to_string(),
                    });
                }
            }
        }
    }
}

pub struct Reads;

impl Reads {
    pub fn run(slack: &dyn Slack, conn: &Db, watch: &Watch, now: i64) -> Round {
        let who = match slack.who() {
            Ok(who) => who,
            Err(fail) => return Round::stopped(fail),
        };
        let all_channels = match slack.channels() {
            Ok(channels) => channels,
            Err(fail) => return Round::stopped(fail),
        };
        let fallback_oldest = SlackTs::format_secs(now - FIRST_BACK);
        let ctx = RunCtx {
            slack,
            kept: Kept::on(conn),
            me: &who.user_id,
            workspace_url: &who.url,
            fallback_oldest: &fallback_oldest,
            now,
        };
        let mut round = Round::default();
        if !ctx.read_channels(all_channels, watch, &mut round) {
            return round;
        }
        if !ctx.read_mentions(&mut round) {
            return round;
        }
        ctx.read_active_threads(&mut round);
        round
    }
}

fn stops_round(fail: &Fail) -> bool {
    matches!(
        fail,
        Fail::Limited { .. }
            | Fail::Network { .. }
            | Fail::NoToken(_)
            | Fail::Refused(_)
            | Fail::Scope(_)
    )
}

#[cfg(test)]
#[path = "tests/reads.rs"]
mod tests;
