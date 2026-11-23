//! The menu-bar icon and its panel for the native window (`GET /api/panel`): the icon's count and look, the state in full,
//! the four tiles with their first rows, the switches and the check interval's choices. The page works the same out in
//! `panelLists` and `panelChip` of `dashboard/index.html` and `menuBarIcon` of the Swift app (gone with part 36a); the window draws
//! what is here and works nothing out.
use prw_core::clock;
use prw_settings::actions::interval_text;
use serde_json::{json, Value};

use crate::mineband::MineBand;
use crate::mineentry::{list, text, truthy};
use crate::panelbar::PanelBar;
use crate::reviewband::ReviewBand;
use crate::status::CHECK_PRESETS;

/// A list shows this many rows; the rest is "+3 more", on its pane.
const ROWS: usize = 5;

/// A review pass under ten seconds old reads "just now".
const JUST_NOW: i64 = 10;

/// The panel's answer.
pub struct Panel<'a> {
    answer: &'a Value,
    now: i64,
}

impl<'a> Panel<'a> {
    /// The panel from the whole state `answer` (`/api/status`, header included): `{configured, yourTurn, needsYou, count,
    /// look, line, tip, state, off, manual, interval, presets, tiles, switches, errors, running, update, version, pauseNote,
    /// banner, check}`. `look` is
    /// `{badge, dot, grey}`: shut down gives the `off` badge, a critical error the dot, and shut down, Manual or no network
    /// grey the icon. `state` is the chip in full, `{text, since, at, tone, off}`; `at` is the last check's time in seconds while `text` is its age.
    pub fn of(answer: &'a Value, now: i64) -> Value {
        Panel { answer, now }.json()
    }

    fn json(&self) -> Value {
        let (turn, needs) = (self.your_turn(), self.needs_you());
        let watcher = &self.answer["watcher"];
        let (off, manual) = (
            truthy(&watcher["off"]),
            watcher["interval"].as_i64() == Some(0),
        );
        let paused = truthy(&watcher["paused"]);
        let critical = self.answer["errors"]["worst"] == "critical";
        let line = self.line(turn, needs);
        let bar = PanelBar::new(self.answer, self.now);
        json!({
            "configured": truthy(&self.answer["configured"]),
            "yourTurn": turn, "needsYou": needs, "count": turn + needs,
            "look": {"badge": off.then_some("off"), "dot": critical, "grey": off || manual || paused},
            "tip": self.tip(&line, manual, critical),
            "line": line, "state": self.state(),
            "off": off, "manual": manual, "interval": watcher["interval"],
            "presets": CHECK_PRESETS.map(|seconds| json!({"seconds": seconds, "text": interval_text(seconds)})),
            "tiles": self.tiles(),
            "switches": self.switches(),
            "errors": {"open": self.answer["errors"]["open"].as_u64().unwrap_or(0), "worst": self.answer["errors"]["worst"]},
            "running": self.running(),
            "update": self.update(),
            "version": bar.version(), "pauseNote": bar.pause_note(), "banner": bar.banner(), "check": bar.check(),
        })
    }

    /// The open PRs of others whose turn it is.
    fn your_turn(&self) -> usize {
        self.prs().iter().filter(|pr| pr["turn"] == "me").count()
    }

    /// The PRs of yours that wait for your call.
    fn needs_you(&self) -> usize {
        let needs = |pr: &&Value| truthy(&pr["mineState"]["needs"]);
        list(&self.answer["myPrs"]).iter().filter(needs).count()
    }

    fn prs(&self) -> Vec<&Value> {
        list(&self.answer["repos"])
            .iter()
            .flat_map(|repo| list(&repo["prs"]))
            .collect()
    }

    /// What the menu's first line and the panel's say: "2 need your call · 1 PR: your turn".
    fn line(&self, turn: usize, needs: usize) -> String {
        if !truthy(&self.answer["configured"]) {
            return "Not set up yet".into();
        }
        if truthy(&self.answer["watcher"]["off"]) {
            return "Watcher off".into();
        }
        let calls = match needs {
            0 => None,
            1 => Some("1 needs your call".to_string()),
            n => Some(format!("{n} need your call")),
        };
        let yours = match turn {
            0 => None,
            1 => Some("1 PR: your turn".to_string()),
            n => Some(format!("{n} PRs: your turn")),
        };
        let said: Vec<String> = calls.into_iter().chain(yours).collect();
        match said.is_empty() {
            true => "Nothing waits for you".into(),
            false => said.join(" · "),
        }
    }

    /// The icon's hover: the state when it is shut down or has no network, else the line, then Manual and a critical error.
    fn tip(&self, line: &str, manual: bool, critical: bool) -> String {
        let watcher = &self.answer["watcher"];
        let since = |at: &Value| {
            clock::parse(text(at)).map_or(String::new(), |at| {
                format!(" since {}", clock::when(at, self.now))
            })
        };
        let state = if truthy(&watcher["off"]) {
            Some(format!("shut down{}", since(&watcher["off"]["since"])))
        } else if truthy(&watcher["paused"]) {
            Some(format!(
                "paused: can't reach GitHub or Claude{}",
                since(&watcher["paused"]["since"])
            ))
        } else {
            None
        };
        let mut tip = format!("PR Watch: {}", state.as_deref().unwrap_or(line));
        if manual && state.is_none() {
            tip.push_str(" · Manual");
        }
        if critical {
            tip.push_str(" · a critical error: see Errors");
        }
        tip
    }

    /// The chip in full: "Shut down since 21:50", "Checking", "2 min ago" or the health's own words, and its colour.
    fn state(&self) -> Value {
        let (watcher, health) = (&self.answer["watcher"], &self.answer["health"]);
        if truthy(&watcher["off"]) {
            let since =
                clock::parse(text(&watcher["off"]["since"])).map(|at| clock::when(at, self.now));
            return json!({"text": "Shut down", "since": since, "tone": "red", "off": true});
        }
        let tone = match text(&health["level"]) {
            "" => "grey",
            level => level,
        };
        let finished = clock::parse(text(&watcher["lastFinished"]));
        let (words, at) = if health["kind"] != "ok" {
            (text(&health["text"]).to_string(), None)
        } else if truthy(&watcher["checking"]) {
            ("Checking".to_string(), None)
        } else {
            match finished {
                None => ("no check yet".to_string(), None),
                Some(at) if self.now - at < JUST_NOW => ("just now".to_string(), Some(at)),
                Some(at) => (format!("{} ago", clock::span(self.now - at)), Some(at)),
            }
        };
        json!({"text": words, "since": null, "at": at, "tone": tone, "off": false})
    }

    /// The four tiles, each with its count, its caption and its first rows.
    fn tiles(&self) -> Vec<Value> {
        let bands = ReviewBand::window(self.answer, &|_| None, self.now);
        let rows = |name: &str| -> Vec<Value> {
            list(&bands["bands"])
                .iter()
                .find(|band| band["name"] == name)
                .map_or(vec![], |band| list(&band["rows"]).to_vec())
        };
        let mut me = rows("me");
        me.sort_by_key(|row| {
            (
                row["lines"].as_i64().unwrap_or(0),
                row["number"].as_i64().unwrap_or(0),
            )
        });
        let ready = rows("ready");
        let me: Vec<Value> = me
            .iter()
            .map(|row| Self::row(row, String::new(), ""))
            .chain(
                ready
                    .iter()
                    .map(|row| Self::row(row, "ready".into(), "green")),
            )
            .collect();
        let words = |row: &Value| {
            (
                text(&row["words"]).to_string(),
                text(&row["tone"]).to_string(),
            )
        };
        let own = |name: &str| -> Vec<Value> {
            rows(name)
                .iter()
                .map(|row| {
                    let (said, tone) = words(row);
                    Self::row(row, said, &tone)
                })
                .collect()
        };
        let band = MineBand::band(self.answer, &|_| None, self.now);
        let mine: Vec<Value> = list(&band["cards"])
            .iter()
            .map(|card| {
                let said = text(&card["word"]).to_string();
                Self::row(card, said, text(&card["colour"]))
            })
            .collect();
        vec![
            Self::tile("me", "your turn", "Your turn", me),
            Self::tile("reviewing", "reviewing", "Reviewing now", own("reviewing")),
            Self::tile("queued", "queued", "Queued", own("queued")),
            Self::tile("mine", "my PRs", "My PRs", mine),
        ]
    }

    /// One line: the repo, the title, the right-hand words with their tone, and the PR's address.
    fn row(row: &Value, said: String, tone: &str) -> Value {
        let said = if said.is_empty() {
            format!("#{}", row["number"])
        } else {
            said
        };
        json!({
            "repo": row["repo"], "number": row["number"], "title": row["title"], "url": row["url"],
            "right": {"text": said, "tone": tone},
        })
    }

    fn tile(id: &str, name: &str, caption: &str, rows: Vec<Value>) -> Value {
        let count = rows.len();
        let caption = match id {
            "mine" => format!("{caption} · {count} · private reviews"),
            _ => format!("{caption} · {count}"),
        };
        json!({
            "id": id, "name": name, "count": count, "caption": caption,
            "more": count.saturating_sub(ROWS), "rows": rows.into_iter().take(ROWS).collect::<Vec<_>>(),
        })
    }

    /// The four switches of the panel's menu, by the page's own words (`<id>-on`, `<id>-off`).
    fn switches(&self) -> Vec<Value> {
        let answer = self.answer;
        let one = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "on": on});
        vec![
            one(
                "auto-review",
                "Automatic review",
                truthy(&answer["autoReview"]["enabled"]),
            ),
            one(
                "notify",
                "Notifications",
                truthy(&answer["watcher"]["notify"]),
            ),
            one(
                "auto-rebase",
                "Auto-rebase",
                truthy(&answer["autoRebase"]["on"]),
            ),
            one(
                "mine-review",
                "Private review of my PRs",
                answer["mineReview"]["on"] != false,
            ),
        ]
    }

    /// The review passes this Mac runs, "api #209": Quit names them first.
    fn running(&self) -> Vec<String> {
        list(&self.answer["background"]["running"])
            .iter()
            .map(|key| text(key).replace('#', " #"))
            .collect()
    }

    /// A release waiting: its version.
    fn update(&self) -> Value {
        let update = &self.answer["update"];
        let behind = update["behind"].as_u64().unwrap_or(0) > 0;
        match (behind, update["newVersion"].as_str()) {
            (true, Some(version)) => json!({"version": version}),
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
#[path = "tests/panel.rs"]
mod tests;
