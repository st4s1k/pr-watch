use prw_answers::panel::{
    Badge, IconLook, PanelAfterHours, PanelAnswer, PanelChip, PanelErrors, PanelHours, PanelPreset,
    PanelRight, PanelRow, PanelSwitch, PanelTile, PanelTone, PanelUpdate,
};
use prw_answers::reviews::{ReviewBand as ReviewBandAnswer, ReviewRow};
use prw_answers::updates::UpdateStatus;
use prw_settings::actions::interval_text;
use prw_types::clock;
use serde_json::Value;

use crate::mineband::MineBand;
use crate::mineentry::{list, text, truthy};
use crate::panelbar::PanelBar;
use crate::reviewband::ReviewBand;
use crate::status::CHECK_PRESETS;

const ROWS: usize = 5;

const JUST_NOW: i64 = 10;

pub struct IconInputs<'a> {
    pub configured: bool,
    pub your_turn: usize,
    pub needs_you: usize,
    pub watcher: &'a Value,
    pub errors_open: usize,
    pub errors_worst: Option<&'a str>,
    pub update: &'a UpdateStatus,
    pub plus_migration: bool,
    pub now: i64,
}

pub struct Bands<'a> {
    pub reviews: &'a [ReviewBandAnswer],
    pub mine: &'a Value,
}

pub struct Panel<'a> {
    answer: &'a Value,
    update: &'a UpdateStatus,
    now: i64,
    plus: bool,
    bands: Bands<'a>,
}

impl Panel<'_> {
    pub fn of_typed(answer: &Value, update: &UpdateStatus, now: i64, plus: bool) -> PanelAnswer {
        let reviews = ReviewBand::window(answer, now);
        let mine = if plus {
            MineBand::band(answer, now)
        } else {
            Value::Null
        };
        let bands = Bands {
            reviews: &reviews.bands,
            mine: &mine,
        };
        Self::of_bands(answer, update, now, plus, bands)
    }

    pub fn of_bands(
        answer: &Value,
        update: &UpdateStatus,
        now: i64,
        plus: bool,
        bands: Bands<'_>,
    ) -> PanelAnswer {
        Panel {
            answer,
            update,
            now,
            plus,
            bands,
        }
        .typed()
    }

    pub fn of_icon(inputs: &IconInputs<'_>) -> PanelAnswer {
        let (off, manual) = (
            truthy(&inputs.watcher["off"]),
            truthy(&inputs.watcher["manual"]),
        );
        let paused = truthy(&inputs.watcher["paused"]);
        let critical = inputs.errors_worst == Some("critical");
        let line = Self::line_for(
            inputs.configured,
            off,
            inputs.your_turn,
            inputs.needs_you,
            false,
        );
        PanelAnswer {
            configured: inputs.configured,
            your_turn: inputs.your_turn,
            needs_you: inputs.needs_you,
            count: inputs.your_turn + inputs.needs_you,
            look: IconLook {
                badge: off.then_some(Badge::Off),
                dot: critical,
                grey: off || manual || paused,
            },
            tip: Self::tip_for(inputs.watcher, inputs.now, &line, manual, critical),
            line,
            panel_line: Self::line_for(
                inputs.configured,
                off,
                inputs.your_turn,
                inputs.needs_you,
                true,
            ),
            off,
            manual,
            interval: inputs.watcher["interval"].as_i64().unwrap_or(0),
            errors: PanelErrors {
                open: inputs.errors_open,
                worst: inputs.errors_worst.map(str::to_string),
            },
            update: inputs.update.available().map(|version| PanelUpdate {
                version: version.to_string(),
            }),
            plus_migration: Some(inputs.plus_migration),
            ..PanelAnswer::default()
        }
    }

    fn typed(&self) -> PanelAnswer {
        let (turn, needs) = (self.your_turn(), self.needs_you());
        let bar = PanelBar::new(self.answer, self.update, self.now);
        let mut answer = Self::of_icon(&IconInputs {
            configured: truthy(&self.answer["configured"]),
            your_turn: turn,
            needs_you: needs,
            watcher: &self.answer["watcher"],
            errors_open: usize::try_from(self.answer["errors"]["open"].as_u64().unwrap_or(0))
                .unwrap_or(0),
            errors_worst: self.answer["errors"]["worst"].as_str(),
            update: self.update,
            plus_migration: truthy(&self.answer["plusMigration"]),
            now: self.now,
        });
        answer.state = self.state();
        answer.after_hours = self.after_hours();
        answer.hours = self.hours();
        answer.presets = CHECK_PRESETS
            .map(|seconds| PanelPreset {
                seconds,
                text: interval_text(seconds),
            })
            .to_vec();
        answer.tiles = self.tiles();
        answer.switches = self.switches();
        answer.running = self.running();
        answer.version = bar.version();
        answer.cli_source = bar.cli_source_typed();
        answer.pause_note = bar.pause_note_typed();
        answer.provider_note = bar.provider_note_typed();
        answer.banner = bar.banner_typed();
        answer.check = bar.check_typed();
        answer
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

    fn line_for(
        configured: bool,
        off: bool,
        turn: usize,
        needs: usize,
        beside_tiles: bool,
    ) -> String {
        if !configured {
            return "Not set up yet".into();
        }
        if off {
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

    fn tip_for(watcher: &Value, now: i64, line: &str, manual: bool, critical: bool) -> String {
        let since = |at: &Value| {
            clock::parse(text(at)).map_or(String::new(), |at| {
                format!(" since {}", clock::when(at, now))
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

    fn state(&self) -> PanelChip {
        let (watcher, health) = (&self.answer["watcher"], &self.answer["health"]);
        if truthy(&watcher["off"]) {
            let since =
                clock::parse(text(&watcher["off"]["since"])).map(|at| clock::when(at, self.now));
            return PanelChip {
                text: "Shut down".into(),
                since,
                at: None,
                tone: PanelTone::Red,
                off: true,
            };
        }
        let tone = match text(&health["level"]) {
            "" => PanelTone::Grey,
            level => PanelTone::of(level),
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
        PanelChip {
            text: words,
            since: None,
            at,
            tone,
            off: false,
        }
    }

    fn tiles(&self) -> Vec<PanelTile> {
        let all_rows: Vec<&ReviewRow> = self
            .bands
            .reviews
            .iter()
            .flat_map(|band| &band.rows)
            .collect();
        let tag_is =
            |row: &ReviewRow, words: &str| row.tag.as_ref().is_some_and(|tag| tag.words == words);
        let mut me: Vec<&ReviewRow> = all_rows
            .iter()
            .copied()
            .filter(|row| row.needs_you.unwrap_or(false))
            .collect();
        me.sort_by_key(|row| {
            (
                tag_is(row, "Ready to approve"),
                row.lines.unwrap_or(0),
                row.number,
            )
        });
        let me: Vec<PanelRow> = me
            .into_iter()
            .map(|row| {
                if tag_is(row, "Ready to approve") {
                    Self::review_row(row, "ready".into(), PanelTone::Green)
                } else {
                    Self::review_row(row, String::new(), PanelTone::Plain)
                }
            })
            .collect();
        let with_tag = |name: &str| -> Vec<PanelRow> {
            all_rows
                .iter()
                .copied()
                .filter(|row| tag_is(row, name))
                .map(|row| Self::review_row(row, row.words.clone(), PanelTone::Plain))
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
            let mine: Vec<PanelRow> = list(&self.bands.mine["cards"])
                .iter()
                .map(|card| {
                    let said = text(&card["word"]).to_string();
                    Self::row(card, said, PanelTone::of(text(&card["colour"])))
                })
                .collect();
            tiles.push(Self::tile("mine", "my PRs", "My PRs", mine));
        }
        tiles
    }

    fn review_row(row: &ReviewRow, said: String, tone: PanelTone) -> PanelRow {
        let said = if said.is_empty() {
            format!("#{}", row.number)
        } else {
            said
        };
        PanelRow {
            repo: row.repo.clone(),
            number: row.number,
            title: row.title.clone(),
            url: row.url.clone(),
            right: PanelRight { text: said, tone },
        }
    }

    fn row(row: &Value, said: String, tone: PanelTone) -> PanelRow {
        let number = prw_types::PrNumber::new(row["number"].as_u64().unwrap_or(0));
        let said = if said.is_empty() {
            format!("#{number}")
        } else {
            said
        };
        PanelRow {
            repo: text(&row["repo"]).to_string(),
            number,
            title: text(&row["title"]).to_string(),
            url: text(&row["url"]).to_string(),
            right: PanelRight { text: said, tone },
        }
    }

    fn tile(id: &str, name: &str, caption: &str, rows: Vec<PanelRow>) -> PanelTile {
        let count = rows.len();
        let caption = match id {
            "mine" => format!("{caption} · private reviews"),
            _ => caption.to_string(),
        };
        PanelTile {
            id: id.into(),
            name: name.into(),
            count,
            caption,
            more: count.saturating_sub(ROWS),
            rows: rows.into_iter().take(ROWS).collect(),
        }
    }

    fn switches(&self) -> Vec<PanelSwitch> {
        let answer = self.answer;
        let hours = &answer["autoReview"]["hours"];
        let from = hours["from"].as_str().unwrap_or("08:00");
        let to = hours["to"].as_str().unwrap_or("19:00");
        let working_hours = format!("Working hours \u{b7} {from}\u{2013}{to}");
        let one = |id: &str, name: &str, on: bool| PanelSwitch {
            id: id.into(),
            name: name.into(),
            on,
        };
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
            one("working-hours", &working_hours, truthy(&hours["on"])),
        ]
    }

    fn running(&self) -> Vec<String> {
        list(&self.answer["background"]["running"])
            .iter()
            .map(|key| text(key).replace('#', " #"))
            .collect()
    }

    fn after_hours(&self) -> Option<PanelAfterHours> {
        let after = &self.answer["watcher"]["afterHours"];
        after.is_object().then(|| PanelAfterHours {
            every: after["every"].as_i64().unwrap_or(0),
            next: text(&after["next"]).to_string(),
            from: text(&after["from"]).to_string(),
        })
    }

    fn hours(&self) -> PanelHours {
        let hours = &self.answer["autoReview"]["hours"];
        PanelHours {
            on: truthy(&hours["on"]),
            from: hours["from"].as_str().unwrap_or("08:00").to_string(),
            to: hours["to"].as_str().unwrap_or("19:00").to_string(),
            after_every: hours["afterEvery"].as_i64().unwrap_or(3600),
        }
    }
}

#[cfg(test)]
#[path = "tests/panel.rs"]
mod tests;
