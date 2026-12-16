use prw_settings::actions::interval_text;
use prw_types::clock;
use serde_json::{json, Value};

use crate::mineband::MineBand;
use crate::mineentry::{list, text, truthy};
use crate::panelbar::PanelBar;
use crate::reviewband::ReviewBand;
use crate::status::CHECK_PRESETS;

const ROWS: usize = 5;

const JUST_NOW: i64 = 10;

pub struct Panel<'a> {
    answer: &'a Value,
    now: i64,
    plus: bool,
}

impl<'a> Panel<'a> {
    pub fn of(answer: &'a Value, now: i64) -> Value {
        Self::of_for(answer, now, true)
    }

    pub fn of_for(answer: &'a Value, now: i64, plus: bool) -> Value {
        Panel { answer, now, plus }.json()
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
        let line = self.line(turn, needs, false);
        let bar = PanelBar::new(self.answer, self.now);
        json!({
            "configured": truthy(&self.answer["configured"]),
            "yourTurn": turn, "needsYou": needs, "count": turn + needs,
            "look": {"badge": off.then_some("off"), "dot": critical, "grey": off || manual || paused},
            "tip": self.tip(&line, manual, critical),
            "line": line, "panelLine": self.line(turn, needs, true), "state": self.state(),
            "off": off, "manual": manual, "interval": watcher["interval"],
            "afterHours": self.after_hours(), "hours": self.hours(),
            "presets": CHECK_PRESETS.map(|seconds| json!({"seconds": seconds, "text": interval_text(seconds)})),
            "tiles": self.tiles(),
            "switches": self.switches(),
            "errors": {"open": self.answer["errors"]["open"].as_u64().unwrap_or(0), "worst": self.answer["errors"]["worst"]},
            "running": self.running(),
            "update": self.update(),
            "plusMigration": truthy(&self.answer["plusMigration"]),
            "version": bar.version(), "cliSource": bar.cli_source(), "pauseNote": bar.pause_note(), "providerNote": bar.provider_note(), "banner": bar.banner(), "check": bar.check(),
        })
    }

    fn your_turn(&self) -> usize {
        self.prs()
            .iter()
            .filter(|pr| truthy(&pr["needsYou"]))
            .count()
    }

    fn needs_you(&self) -> usize {
        if !self.plus {
            return 0;
        }
        let needs = |pr: &&Value| truthy(&pr["mineState"]["needs"]);
        list(&self.answer["myPrs"]).iter().filter(needs).count()
    }

    fn prs(&self) -> Vec<&Value> {
        list(&self.answer["repos"])
            .iter()
            .flat_map(|repo| list(&repo["prs"]))
            .collect()
    }

    fn line(&self, turn: usize, needs: usize, beside_tiles: bool) -> String {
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
            _ if beside_tiles => None,
            0 => None,
            1 => Some("1 PR needs you".to_string()),
            n => Some(format!("{n} PRs need you")),
        };
        let said: Vec<String> = calls.into_iter().chain(yours).collect();
        match said.is_empty() {
            true if beside_tiles && turn > 0 => String::new(),
            true => "Nothing waits for you".into(),
            false => said.join(" · "),
        }
    }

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
                "paused: can't reach GitHub or the AI provider{}",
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

    fn tiles(&self) -> Vec<Value> {
        let bands = ReviewBand::window(self.answer, self.now);
        let all_rows: Vec<Value> = list(&bands["bands"])
            .iter()
            .flat_map(|band| list(&band["rows"]).to_vec())
            .collect();
        let tag_is = |row: &Value, words: &str| text(&row["tag"]["words"]) == words;
        let mut me: Vec<Value> = all_rows
            .iter()
            .filter(|row| truthy(&row["needsYou"]))
            .cloned()
            .collect();
        me.sort_by_key(|row| {
            (
                tag_is(row, "Ready to approve"),
                row["lines"].as_i64().unwrap_or(0),
                row["number"].as_i64().unwrap_or(0),
            )
        });
        let me: Vec<Value> = me
            .iter()
            .map(|row| {
                if tag_is(row, "Ready to approve") {
                    Self::row(row, "ready".into(), "green")
                } else {
                    Self::row(row, String::new(), "")
                }
            })
            .collect();
        let with_tag = |name: &str| -> Vec<Value> {
            all_rows
                .iter()
                .filter(|row| tag_is(row, name))
                .map(|row| Self::row(row, text(&row["words"]).to_string(), text(&row["tone"])))
                .collect()
        };
        let mut tiles = vec![
            Self::tile("me", "needs you", "Needs you", me),
            Self::tile(
                "reviewing",
                "reviewing",
                "Reviewing now",
                with_tag("Reviewing"),
            ),
            Self::tile("queued", "queued", "Queued", with_tag("Queued")),
        ];
        if self.plus {
            let band = MineBand::band(self.answer, self.now);
            let mine: Vec<Value> = list(&band["cards"])
                .iter()
                .map(|card| {
                    let said = text(&card["word"]).to_string();
                    Self::row(card, said, text(&card["colour"]))
                })
                .collect();
            tiles.push(Self::tile("mine", "my PRs", "My PRs", mine));
        }
        tiles
    }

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
            "mine" => format!("{caption} · private reviews"),
            _ => caption.to_string(),
        };
        json!({
            "id": id, "name": name, "count": count, "caption": caption,
            "more": count.saturating_sub(ROWS), "rows": rows.into_iter().take(ROWS).collect::<Vec<_>>(),
        })
    }

    fn switches(&self) -> Vec<Value> {
        let answer = self.answer;
        let one = |id: &str, name: &str, on: bool| json!({"id": id, "name": name, "on": on});
        let mut list = vec![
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
        ];
        if self.plus {
            list.push(one(
                "auto-rebase",
                "Auto-rebase",
                truthy(&answer["autoRebase"]["on"]),
            ));
            list.push(one(
                "mine-review",
                "Private review of my PRs",
                answer["mineReview"]["on"] != false,
            ));
        }
        list
    }

    fn running(&self) -> Vec<String> {
        list(&self.answer["background"]["running"])
            .iter()
            .map(|key| text(key).replace('#', " #"))
            .collect()
    }

    fn update(&self) -> Value {
        let update = &self.answer["update"];
        let behind = update["behind"].as_u64().unwrap_or(0) > 0;
        match (behind, update["newVersion"].as_str()) {
            (true, Some(version)) => json!({"version": version}),
            _ => Value::Null,
        }
    }

    fn after_hours(&self) -> Value {
        let after = &self.answer["watcher"]["afterHours"];
        if after.is_object() {
            json!({
                "every": after["every"],
                "next": after["next"],
                "from": after["from"],
            })
        } else {
            Value::Null
        }
    }

    fn hours(&self) -> Value {
        let hours = &self.answer["autoReview"]["hours"];
        json!({
            "on": truthy(&hours["on"]),
            "from": hours["from"].as_str().unwrap_or("08:00"),
            "to": hours["to"].as_str().unwrap_or("19:00"),
            "afterEvery": hours["afterEvery"].as_i64().unwrap_or(3600),
        })
    }
}

#[cfg(test)]
#[path = "tests/panel.rs"]
mod tests;
