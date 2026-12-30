use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use prw_core::named::Named;
use prw_core::slack::{Message, SlackTs};
use prw_store::store::{params, Db};
use prw_types::failure::Failure;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub channel: String,
    pub name: String,
    pub kind: String,
    pub ts: String,
    pub read_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptMessage {
    pub channel: String,
    pub channel_name: String,
    pub channel_kind: String,
    pub ts: String,
    pub thread: String,
    pub user: String,
    pub text: String,
    pub replies: u32,
    pub link: String,
    pub mention: bool,
    pub unread: bool,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedThread {
    pub channel: String,
    pub channel_name: String,
    pub ts: String,
    pub thread: String,
    pub user: String,
    pub text: String,
    pub replies: u32,
    pub link: String,
    pub at: i64,
}

pub struct ActiveThread {
    pub channel: String,
    pub thread: String,
    pub latest_ts: String,
}

pub struct Kept<'a> {
    conn: &'a Db,
}

impl<'a> Kept<'a> {
    pub const MENTIONS_CHANNEL: &'static str = "@mentions";

    pub fn on(conn: &'a Db) -> Self {
        Self { conn }
    }

    pub fn cursor(&self, channel: &str) -> Result<Option<Cursor>, Failure> {
        self.conn
            .rx()
            .query_opt(
                "SELECT channel, name, kind, ts, read_at FROM slack_cursors WHERE channel = ?1",
                [channel],
                |row| {
                    Ok(Cursor {
                        channel: row.get(0)?,
                        name: row.get(1)?,
                        kind: row.get(2)?,
                        ts: row.get(3)?,
                        read_at: row.get(4)?,
                    })
                },
            )
            .map_err(Failure::from)
    }

    pub fn last_read_at(&self) -> Result<Option<i64>, Failure> {
        self.conn
            .rx()
            .query_opt("SELECT MAX(read_at) FROM slack_cursors", [], |row| {
                row.get::<_, Option<i64>>(0)
            })
            .map(Option::flatten)
            .map_err(Failure::from)
    }

    pub fn save_batch(
        &self,
        cursor: &Cursor,
        messages: &[Message],
        me: &str,
        force_mention: bool,
        now: i64,
    ) -> Result<usize, Failure> {
        let mut newest = cursor.ts.clone();
        for msg in messages {
            if newest.is_empty() || SlackTs::compare(&msg.ts, &newest) == Ordering::Greater {
                newest.clone_from(&msg.ts);
            }
        }
        let mention_needle = if me.is_empty() {
            String::new()
        } else {
            format!("<@{me}>")
        };
        let count = messages.len();
        self.conn.write(|tx| {
            for msg in messages {
                Self::upsert_message(tx, msg, &mention_needle, me, force_mention, now)?;
            }
            tx.exec(
                "INSERT INTO slack_cursors (channel, name, kind, ts, read_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (channel) DO UPDATE SET
                     name = excluded.name,
                     kind = excluded.kind,
                     ts = excluded.ts,
                     read_at = excluded.read_at",
                params![
                    cursor.channel,
                    cursor.name,
                    cursor.kind,
                    newest,
                    cursor.read_at
                ],
            )
            .map_err(Failure::from)?;
            Ok::<_, Failure>(())
        })?;
        Ok(count)
    }

    pub fn save_replies(&self, messages: &[Message], me: &str, now: i64) -> Result<usize, Failure> {
        if messages.is_empty() {
            return Ok(0);
        }
        let mention_needle = if me.is_empty() {
            String::new()
        } else {
            format!("<@{me}>")
        };
        let mut parents: HashSet<(String, String)> = HashSet::new();
        for msg in messages {
            let parent = if msg.thread.is_empty() {
                msg.ts.as_str()
            } else {
                msg.thread.as_str()
            };
            parents.insert((msg.channel.clone(), parent.to_string()));
        }
        let count = messages.len();
        self.conn.write(|tx| {
            for msg in messages {
                Self::upsert_message(tx, msg, &mention_needle, me, false, now)?;
            }
            for (channel, parent) in &parents {
                tx.exec(
                    "UPDATE slack_messages
                     SET replies = MAX(
                         replies,
                         (SELECT COUNT(*) FROM slack_messages
                          WHERE channel = ?1 AND thread = ?2 AND ts != ?2)
                     )
                     WHERE channel = ?1 AND ts = ?2",
                    params![channel, parent],
                )
                .map_err(Failure::from)?;
            }
            Ok::<_, Failure>(())
        })?;
        Ok(count)
    }

    fn upsert_message(
        tx: &prw_store::store::Tx<'_>,
        msg: &Message,
        mention_needle: &str,
        me: &str,
        force_mention: bool,
        now: i64,
    ) -> Result<(), Failure> {
        let is_mention =
            force_mention || (!mention_needle.is_empty() && msg.text.contains(mention_needle));
        let is_unread = me.is_empty() || msg.user != me;
        let msg_at =
            SlackTs::parse(&msg.ts).map_or(now, |parsed| match i64::try_from(parsed.sec) {
                Ok(secs) => secs,
                Err(_) => now,
            });
        tx.exec(
            "INSERT INTO slack_messages (channel, ts, thread, user, text, replies, link, mention, unread, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (channel, ts) DO UPDATE SET
                 thread = CASE WHEN excluded.thread != '' THEN excluded.thread ELSE slack_messages.thread END,
                 text = excluded.text,
                 replies = MAX(slack_messages.replies, excluded.replies),
                 link = CASE WHEN excluded.link != '' THEN excluded.link ELSE slack_messages.link END,
                 mention = MAX(slack_messages.mention, excluded.mention)",
            params![
                msg.channel,
                msg.ts,
                msg.thread,
                msg.user,
                msg.text,
                i64::from(msg.replies),
                msg.link,
                i64::from(is_mention),
                i64::from(is_unread),
                msg_at,
            ],
        )
        .map_err(Failure::from)?;
        let named = Named::of(&msg.text);
        let thread_ts = if msg.thread.is_empty() {
            msg.ts.as_str()
        } else {
            msg.thread.as_str()
        };
        for (repo, number) in &named.pulls {
            let target = Named::pull_target(repo, *number);
            tx.exec(
                "INSERT OR REPLACE INTO slack_links (kind, target, channel, ts, thread)
                 VALUES ('pr', ?1, ?2, ?3, ?4)",
                params![target, msg.channel, msg.ts, thread_ts],
            )
            .map_err(Failure::from)?;
        }
        for ticket in &named.tickets {
            tx.exec(
                "INSERT OR REPLACE INTO slack_links (kind, target, channel, ts, thread)
                 VALUES ('ticket', ?1, ?2, ?3, ?4)",
                params![ticket.as_str(), msg.channel, msg.ts, thread_ts],
            )
            .map_err(Failure::from)?;
        }
        Ok(())
    }

    pub fn touch_read_at(&self, cursor: &Cursor) -> Result<(), Failure> {
        self.conn.write(|tx| {
            tx.exec(
                "INSERT INTO slack_cursors (channel, name, kind, ts, read_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (channel) DO UPDATE SET
                     name = excluded.name,
                     kind = excluded.kind,
                     read_at = excluded.read_at",
                params![
                    cursor.channel,
                    cursor.name,
                    cursor.kind,
                    cursor.ts,
                    cursor.read_at
                ],
            )
            .map_err(Failure::from)?;
            Ok(())
        })
    }

    pub fn mark_read(&self, channel: &str, upto_ts: &str) -> Result<usize, Failure> {
        let unread_ts: Vec<String> = self
            .conn
            .rx()
            .query_map(
                "SELECT ts FROM slack_messages WHERE channel = ?1 AND unread = 1",
                [channel],
                |row| row.get(0),
            )
            .map_err(Failure::from)?;
        let matching: Vec<String> = unread_ts
            .into_iter()
            .filter(|ts| upto_ts.is_empty() || SlackTs::compare(ts, upto_ts) != Ordering::Greater)
            .collect();
        if matching.is_empty() {
            return Ok(0);
        }
        let changed = matching.len();
        self.conn.write(|tx| {
            for ts in &matching {
                tx.exec(
                    "UPDATE slack_messages SET unread = 0 WHERE channel = ?1 AND ts = ?2",
                    params![channel, ts],
                )
                .map_err(Failure::from)?;
            }
            Ok::<_, Failure>(())
        })?;
        Ok(changed)
    }

    pub fn unread_count(&self) -> Result<usize, Failure> {
        let count: i64 = self
            .conn
            .rx()
            .query_row(
                "SELECT COUNT(*) FROM slack_messages WHERE unread = 1",
                [],
                |row| row.get(0),
            )
            .map_err(Failure::from)?;
        Ok(usize::try_from(count.max(0)).unwrap_or(0))
    }

    pub fn unread(&self) -> Result<Vec<KeptMessage>, Failure> {
        self.query_messages(
            "SELECT m.channel, COALESCE(c.name, ''), COALESCE(c.kind, ''), m.ts, m.thread, m.user, m.text, m.replies, m.link, m.mention, m.unread, m.at
             FROM slack_messages m
             LEFT JOIN slack_cursors c ON c.channel = m.channel
             WHERE m.unread = 1",
            [],
        )
    }

    pub fn mentions(&self) -> Result<Vec<KeptMessage>, Failure> {
        self.query_messages(
            "SELECT m.channel, COALESCE(c.name, ''), COALESCE(c.kind, ''), m.ts, m.thread, m.user, m.text, m.replies, m.link, m.mention, m.unread, m.at
             FROM slack_messages m
             LEFT JOIN slack_cursors c ON c.channel = m.channel
             WHERE m.mention = 1",
            [],
        )
    }

    pub fn inbox(&self, limit: usize) -> Result<Vec<KeptMessage>, Failure> {
        let mut items = self.query_messages(
            "SELECT m.channel, COALESCE(c.name, ''), COALESCE(c.kind, ''), m.ts, m.thread, m.user, m.text, m.replies, m.link, m.mention, m.unread, m.at
             FROM slack_messages m
             LEFT JOIN slack_cursors c ON c.channel = m.channel
             WHERE m.mention = 1 OR m.unread = 1",
            [],
        )?;
        items.sort_by(|a, b| SlackTs::compare(&b.ts, &a.ts));
        items.truncate(limit);
        Ok(items)
    }

    pub fn messages_of(&self, channel: &str) -> Result<Vec<KeptMessage>, Failure> {
        let mut items = self.query_messages(
            "SELECT m.channel, COALESCE(c.name, ''), COALESCE(c.kind, ''), m.ts, m.thread, m.user, m.text, m.replies, m.link, m.mention, m.unread, m.at
             FROM slack_messages m
             LEFT JOIN slack_cursors c ON c.channel = m.channel
             WHERE m.channel = ?1",
            [channel],
        )?;
        items.sort_by(|a, b| SlackTs::compare(&a.ts, &b.ts));
        Ok(items)
    }

    pub fn active_threads(&self, since: i64) -> Result<Vec<ActiveThread>, Failure> {
        let rows: Vec<(String, String)> = self
            .conn
            .rx()
            .query_map(
                "SELECT DISTINCT m.channel, CASE WHEN m.thread != '' THEN m.thread ELSE m.ts END
                 FROM slack_messages m
                 WHERE m.at >= ?1
                   AND (m.mention = 1 OR EXISTS (
                       SELECT 1 FROM slack_links l
                       WHERE l.channel = m.channel AND l.ts = m.ts
                   ))",
                [since],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(Failure::from)?;
        let mut out = Vec::with_capacity(rows.len());
        for (channel, thread) in rows {
            let reply_ts: Vec<String> = self
                .conn
                .rx()
                .query_map(
                    "SELECT ts FROM slack_messages WHERE channel = ?1 AND (thread = ?2 OR ts = ?2)",
                    params![channel, thread],
                    |row| row.get(0),
                )
                .map_err(Failure::from)?;
            let latest_ts = reply_ts
                .into_iter()
                .max_by(|a, b| SlackTs::compare(a, b))
                .unwrap_or_else(|| thread.clone());
            out.push(ActiveThread {
                channel,
                thread,
                latest_ts,
            });
        }
        Ok(out)
    }

    pub fn linked_for_pr(
        &self,
        pr_target: &str,
        tickets: &[String],
    ) -> Result<Vec<LinkedThread>, Failure> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        if !pr_target.is_empty() {
            for item in self.linked_by("pr", pr_target)? {
                if seen.insert((item.channel.clone(), item.thread.clone())) {
                    out.push(item);
                }
            }
        }
        for ticket in tickets {
            if ticket.trim().is_empty() {
                continue;
            }
            for item in self.linked_by("ticket", ticket)? {
                if seen.insert((item.channel.clone(), item.thread.clone())) {
                    out.push(item);
                }
            }
        }
        out.sort_by(|a, b| SlackTs::compare(&b.ts, &a.ts));
        Ok(out)
    }

    pub fn linked_for_ticket(&self, ticket: &str) -> Result<Vec<LinkedThread>, Failure> {
        self.linked_for_pr("", &[ticket.to_string()])
    }

    pub fn all_linked(&self) -> Result<HashMap<(String, String), Vec<LinkedThread>>, Failure> {
        let rows = self
            .conn
            .rx()
            .query_map(
                "SELECT l.kind, l.target, l.channel, COALESCE(c.name, ''), m.ts, l.thread, m.user, m.text, m.replies, m.link, m.at
                 FROM slack_links l
                 JOIN slack_messages m ON m.channel = l.channel AND m.ts = l.ts
                 LEFT JOIN slack_cursors c ON c.channel = l.channel",
                [],
                |row| {
                    let replies: i64 = row.get(8)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        LinkedThread {
                            channel: row.get(2)?,
                            channel_name: row.get(3)?,
                            ts: row.get(4)?,
                            thread: row.get(5)?,
                            user: row.get(6)?,
                            text: row.get(7)?,
                            replies: u32::try_from(replies.max(0)).unwrap_or(0),
                            link: row.get(9)?,
                            at: row.get(10)?,
                        },
                    ))
                },
            )
            .map_err(Failure::from)?;
        let mut by_key: HashMap<(String, String), Vec<LinkedThread>> = HashMap::new();
        for (kind, target, thread) in rows {
            by_key.entry((kind, target)).or_default().push(thread);
        }
        Ok(by_key)
    }

    fn linked_by(&self, kind: &str, target: &str) -> Result<Vec<LinkedThread>, Failure> {
        self.conn
            .rx()
            .query_map(
                "SELECT l.channel, COALESCE(c.name, ''), m.ts, l.thread, m.user, m.text, m.replies, m.link, m.at
                 FROM slack_links l
                 JOIN slack_messages m ON m.channel = l.channel AND m.ts = l.ts
                 LEFT JOIN slack_cursors c ON c.channel = l.channel
                 WHERE l.kind = ?1 AND l.target = ?2",
                params![kind, target],
                |row| {
                    let replies: i64 = row.get(6)?;
                    Ok(LinkedThread {
                        channel: row.get(0)?,
                        channel_name: row.get(1)?,
                        ts: row.get(2)?,
                        thread: row.get(3)?,
                        user: row.get(4)?,
                        text: row.get(5)?,
                        replies: u32::try_from(replies.max(0)).unwrap_or(0),
                        link: row.get(7)?,
                        at: row.get(8)?,
                    })
                },
            )
            .map_err(Failure::from)
    }

    fn query_messages<P: rusqlite::Params>(
        &self,
        sql: &str,
        params: P,
    ) -> Result<Vec<KeptMessage>, Failure> {
        let mut rows = self
            .conn
            .rx()
            .query_map(sql, params, |row| {
                let replies: i64 = row.get(7)?;
                let mention: i64 = row.get(9)?;
                let unread: i64 = row.get(10)?;
                Ok(KeptMessage {
                    channel: row.get(0)?,
                    channel_name: row.get(1)?,
                    channel_kind: row.get(2)?,
                    ts: row.get(3)?,
                    thread: row.get(4)?,
                    user: row.get(5)?,
                    text: row.get(6)?,
                    replies: u32::try_from(replies.max(0)).unwrap_or(0),
                    link: row.get(8)?,
                    mention: mention != 0,
                    unread: unread != 0,
                    at: row.get(11)?,
                })
            })
            .map_err(Failure::from)?;
        rows.sort_by(|a, b| SlackTs::compare(&b.ts, &a.ts));
        Ok(rows)
    }
}
