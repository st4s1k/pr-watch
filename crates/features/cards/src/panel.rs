use prw_answers::myprs::{Band, Card};
use prw_answers::panel::{
    Badge, IconLook, PanelAfterHours, PanelAnswer, PanelChip, PanelErrors, PanelHours, PanelPreset,
    PanelRight, PanelRow, PanelSwitch, PanelTile, PanelTone, PanelUpdate,
};
use prw_answers::reviews::{ReviewBand as ReviewBandAnswer, ReviewRow};
use prw_answers::updates::UpdateStatus;
use prw_answers::watcher::{HealthKind, WatcherState};
use prw_settings::actions::interval_text;
use prw_types::clock;
use serde_json::Value;

use crate::mineband::MineBand;
use crate::mineentry::{list, truthy};
use crate::pageheader::PageHeader;
use crate::panelbar::PanelBar;
use crate::reviewband::ReviewBand;
use crate::status::CHECK_PRESETS;

const ROWS: usize = 5;

const JUST_NOW: i64 = 10;

pub struct IconInputs<'a> {
    pub configured: bool,
    pub your_turn: usize,
    pub needs_you: usize,
    pub watcher: &'a WatcherState,
    pub errors_open: usize,
    pub errors_worst: Option<&'a str>,
    pub update: &'a UpdateStatus,
    pub plus_migration: bool,
    pub now: i64,
}

pub struct Bands<'a> {
    pub reviews: &'a [ReviewBandAnswer],
    pub mine: &'a Band,
}

pub struct Panel<'a> {
    header: &'a PageHeader,
    cards: &'a Value,
    update: &'a UpdateStatus,
    now: i64,
    plus: bool,
    bands: Bands<'a>,
}

impl Panel<'_> {
    pub fn of_typed(
        header: &PageHeader,
        cards: &Value,
        update: &UpdateStatus,
        now: i64,
        plus: bool,
    ) -> PanelAnswer {
        let reviews = ReviewBand::window(header, cards, now);
        let mine = if plus {
            MineBand::band(header, cards, now)
        } else {
            Band::default()
        };
        let bands = Bands {
            reviews: &reviews.bands,
            mine: &mine,
        };
        Self::of_bands(header, cards, update, now, plus, bands)
    }

    pub fn of_bands(
        header: &PageHeader,
        cards: &Value,
        update: &UpdateStatus,
        now: i64,
        plus: bool,
        bands: Bands<'_>,
    ) -> PanelAnswer {
        Panel {
            header,
            cards,
            update,
            now,
            plus,
            bands,
        }
        .typed()
    }

    pub fn of_icon(inputs: &IconInputs<'_>) -> PanelAnswer {
        let (off, manual) = (inputs.watcher.off_since.is_some(), inputs.watcher.manual);
        let paused = inputs.watcher.paused.is_some();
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
            interval: inputs.watcher.interval,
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
        let bar = PanelBar::new(self.header, self.update, self.now);
        let (errors_open, errors_worst) = match &self.header.errors {
            Some(errors) => (errors.open, errors.worst.as_deref()),
            None => (0, None),
        };
        let mut answer = Self::of_icon(&IconInputs {
            configured: self.header.configured,
            your_turn: turn,
            needs_you: needs,
            watcher: &self.header.watcher,
            errors_open,
            errors_worst,
            update: self.update,
            plus_migration: self.header.plus_migration,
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
        answer.pause_note = None;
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
        list(&self.cards["myPrs"]).iter().filter(needs).count()
    }

    fn prs(&self) -> Vec<&Value> {
        list(&self.cards["repos"])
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

    fn tip_for(
        watcher: &WatcherState,
        now: i64,
        line: &str,
        manual: bool,
        critical: bool,
    ) -> String {
        let state = watcher
            .off_since
            .map(|since| format!("shut down since {}", clock::when(since, now)))
            .or_else(|| {
                watcher.paused.as_ref().map(|paused| {
                    format!(
                        "paused: can't reach GitHub or the AI provider since {}",
                        clock::when(paused.since, now)
                    )
                })
            });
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
        let (watcher, health) = (&self.header.watcher, &self.header.health);
        if let Some(since) = watcher.off_since {
            return PanelChip {
                text: "Shut down".into(),
                since: Some(clock::when(since, self.now)),
                at: None,
                tone: PanelTone::Red,
                off: true,
            };
        }
        let tone = match health.level {
            PanelTone::Plain => PanelTone::Grey,
            level => level,
        };
        let (words, at) = if health.kind != HealthKind::Ok {
            (health.text.clone(), None)
        } else if watcher.checking {
            ("Checking".to_string(), None)
        } else {
            match watcher.last_finished {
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
            let mine: Vec<PanelRow> = self.bands.mine.cards.iter().map(Self::mine_row).collect();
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

    fn mine_row(card: &Card) -> PanelRow {
        let said = if card.word.is_empty() {
            format!("#{}", card.number)
        } else {
            card.word.clone()
        };
        PanelRow {
            repo: card.repo.clone(),
            number: card.number,
            title: card.title.clone(),
            url: card.url.clone(),
            right: PanelRight {
                text: said,
                tone: card.colour.panel_tone(),
            },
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
        let hours = &self.header.auto_review.hours;
        let from = if hours.from.is_empty() {
            "08:00"
        } else {
            &hours.from
        };
        let to = if hours.to.is_empty() {
            "19:00"
        } else {
            &hours.to
        };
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
                self.header.auto_review.enabled,
            ),
            one("notify", "Notifications", self.header.watcher.notify),
            one("working-hours", &working_hours, hours.on),
        ]
    }

    fn running(&self) -> Vec<String> {
        self.header
            .background
            .running
            .iter()
            .map(|key| key.replace('#', " #"))
            .collect()
    }

    fn after_hours(&self) -> Option<PanelAfterHours> {
        self.header
            .watcher
            .after_hours
            .as_ref()
            .map(|after| PanelAfterHours {
                every: after.every,
                next: after.next.map(clock::stamp).unwrap_or_default(),
                from: after.from.clone().unwrap_or_default(),
            })
    }

    fn hours(&self) -> PanelHours {
        let hours = &self.header.auto_review.hours;
        PanelHours {
            on: hours.on,
            from: if hours.from.is_empty() {
                "08:00".to_string()
            } else {
                hours.from.clone()
            },
            to: if hours.to.is_empty() {
                "19:00".to_string()
            } else {
                hours.to.clone()
            },
            after_every: hours.after_every,
        }
    }
}

#[cfg(test)]
#[path = "tests/panel.rs"]
mod tests;
