// The runners' sources (specs/session-settings.md): the Source dropdown's list, what a pick really runs on, the card's
// Sources card with the master switches of the API credit and Antigravity (the Plan and Build orders under them are orders.rs), and the hover on the Source of a runner
// whose Antigravity cannot run. It was devboard/hooks/settings.ts (inEffect); the runners' gate reads the same rule here (room.rs).
use crate::cards::{section, Head};
use crate::controls::{web_link, Controls};
use crate::orders::OrdersTable;
use crate::parts::{fill, grid};
use crate::read::quota as quota_of;
use crate::reader::settings::{Settings, Source, JOBS};
use crate::reader::sources::Step;
use crate::reader::when::When;
use crate::run::{cmd, Cmd};
use crate::session::chain::{Chain, ChainSources};
use crate::session::masters::Masters;
use crate::settings::{owner, red_pick};
use crate::theme::{RED, TEXT2, TEXT3};
use crate::{quota, Board};
use eframe::egui::{Label, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;

/// The runners' sources, as one type
pub struct Sources;

impl Sources {
    pub const ALL: [(Source, &str, &str); 4] = [
        (Source::Order, "order", "Order"),
        (Source::Subscription, "subscription", "Subscription"),
        (Source::Api, "api", "API credit"),
        (Source::Antigravity, "antigravity", "Antigravity"),
    ];

    /// When Antigravity's refusal wait ends, if it is still ahead (the read's `antigravity_until`, seconds since 1970); worded for
    /// the card ("back at 18:41") and the hover ("until 18:41"): a time of today's date follows `at`; a time of
    /// another date has its date instead ("back Fri 6 Nov 18:41"), as the wait is the week's and a bare 18:41 reads as today's
    pub fn back(s: &Settings, at: &str) -> Option<String> {
        When::back(
            s.antigravity_until.clone().ok()??,
            Timestamp::now(),
            &TimeZone::system(),
            at,
        )
    }

    /// The model and effort a runner or job runs on for `stage` ("plan" or "build"); empty when unreadable
    fn stage_settings(s: &Settings, key: &str, stage: &str) -> crate::session::Settings {
        if JOBS.iter().any(|(k, ..)| *k == key) {
            return match s.jobs.get(key) {
                Some(j) => crate::session::Settings {
                    model: j.model.as_deref().unwrap_or("").to_string(),
                    effort: j.effort.as_deref().unwrap_or("").to_string(),
                    flows: String::new(),
                },
                None => crate::session::Settings::default(),
            };
        }
        let Some(lane) = s.lanes.get(key) else {
            return crate::session::Settings::default();
        };
        let cell = if stage == "plan" {
            &lane.plan
        } else {
            &lane.build
        };
        crate::session::Settings {
            model: cell.model.as_deref().unwrap_or("").to_string(),
            effort: cell.effort.as_deref().unwrap_or("").to_string(),
            flows: String::new(),
        }
    }

    /// A runner (its key in the settings, "" for the features runner) runs off the subscription now: its pick, Order over the Plan
    /// and Build orders or the single source, comes to the API credit or an Antigravity step that can run, so it spends none of the
    /// Claude week (the maintainer, 2026-11-22: "there should be auto check if agy is available to use it")
    pub fn off_subscription(s: &Settings, settings_key: &str) -> bool {
        let on = |orders: &[Step], pick: Source, row: &crate::session::Settings, label: &str| {
            Self::runs_on(s, orders, pick, row, label) != Source::Subscription
        };
        let Some(pick) = Self::picked(s, settings_key) else {
            return false;
        };
        if JOBS.iter().any(|(k, ..)| *k == settings_key) {
            let stage = Chain::stage(settings_key);
            return on(
                s.orders.of(stage),
                pick,
                &Self::stage_settings(s, settings_key, stage),
                settings_key,
            );
        }
        // the plan (and review) sessions follow the Plan order, the build the Build order: the gate is off only when both start off the subscription
        on(
            &s.orders.plan,
            pick,
            &Self::stage_settings(s, settings_key, "plan"),
            "plan",
        ) && on(
            &s.orders.build,
            pick,
            &Self::stage_settings(s, settings_key, "build"),
            "build",
        )
    }

    /// The credit can run: its switch is on and no used-up hour is ahead
    fn api_runs(s: &Settings) -> bool {
        s.api_credit
            && !matches!(s.used_up, Ok(Some(at)) if Timestamp::now().as_second() < at + 3600)
    }

    /// The source a runner or job picked; none when it is unreadable
    fn picked(s: &Settings, key: &str) -> Option<Source> {
        if JOBS.iter().any(|(k, ..)| *k == key) {
            return s.jobs.get(key)?.source.clone().ok();
        }
        s.lanes.get(key)?.source.clone().ok()
    }

    /// What a runner's or job's pick runs on now: the first ready step of its chain over `orders`
    fn runs_on(
        s: &Settings,
        orders: &[Step],
        pick: Source,
        row: &crate::session::Settings,
        label: &str,
    ) -> Source {
        let masters = Masters {
            api: s.api_credit,
            agy: s.antigravity_on,
        };
        let src = ChainSources {
            order: orders,
            cat: &s.agy,
            excluded: &s.orders.excluded,
            equal: &s.orders.equal,
            company: false,
            keyed: true,
        };
        let steps = Chain::of(&src, pick, masters, row, label);
        match Chain::first_ready(&steps, |step| match step {
            Step::Api => Self::api_runs(s),
            Step::Agy(_) => {
                s.antigravity_on && step.pool().is_none_or(|pool| s.pools_open.contains(&pool))
            } // each step by its own pool, or ready while on if poolless
            Step::Subscription => true,
        }) {
            Some(Step::Api) => Source::Api,
            Some(Step::Agy(_)) => Source::Antigravity,
            _ => Source::Subscription,
        }
    }

    /// What a runner's Source says on hover while its pick, Antigravity, does not run: why its face reads Subscription, and
    /// until when. It is said on the face and once for all in the foot's Antigravity line, not under every row (the
    /// maintainer, 2026-10-31: "maybe it should be in the antigravity line? given that it is the same message")
    pub fn hover(s: &Settings, key: &str) -> Option<String> {
        if Self::picked(s, key) != Some(Source::Antigravity) {
            return None;
        }
        if !s.antigravity_on {
            return Some(
                "Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on."
                    .to_string(),
            );
        }
        Self::back(s, "").filter(|_| !Self::off_subscription(s, key)).map(|when| {
            format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {when}.")
        })
    }

    /// A runner's source dropdown; a source it does not know is shown red as it is stored, with the reason on hover
    pub fn pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str) {
        let id = format!("source {}", owner(key));
        let run = |label: &str| {
            let value = Self::ALL
                .iter()
                .find(|(_, _, w)| *w == label)
                .map_or("", |s| s.1);
            cmd(&["set-setting", owner(key), "source", value])
        };
        let words = Self::ALL.map(|(_, _, words)| words);
        let own = if JOBS.iter().any(|(k, ..)| *k == key) {
            s.jobs
                .get(key)
                .map(|j| j.source.clone())
                .unwrap_or(Ok(Source::Order))
        } else {
            s.lanes
                .get(key)
                .map(|l| l.source.clone())
                .unwrap_or(Ok(Source::Order))
        };
        match own {
            Ok(source) => {
                let is_job = JOBS.iter().any(|(k, ..)| *k == key);
                let stage = if is_job { Chain::stage(key) } else { "build" };
                let label = if is_job { key } else { "build" };
                let shown = if source == Source::Order {
                    source
                } else {
                    Self::runs_on(
                        s,
                        s.orders.of(stage),
                        source,
                        &Self::stage_settings(s, key, stage),
                        label,
                    )
                }; // an Order pick says Order
                let read = Self::ALL
                    .iter()
                    .find(|(v, ..)| *v == shown)
                    .map_or("", |(.., words)| *words);
                Controls::pick(
                    ui,
                    b,
                    &id,
                    read,
                    &words,
                    &[],
                    Self::hover(s, key).as_deref(),
                    run,
                );
            }
            Err(why) => red_pick(ui, b, &id, &why, &words, run),
        }
    }

    /// `api-credit on|off`, `antigravity on|off`
    fn on_off(what: &str, on: bool) -> Cmd {
        cmd(&[what, if on { "on" } else { "off" }])
    }

    /// A note in red, one line, its words on hover
    pub(crate) fn red_note(ui: &mut Ui, why: &str) {
        ui.add(Label::new(RichText::new(why).color(RED)).truncate())
            .on_hover_text(why);
    }

    /// The Sources card: each switch in a row of its own, then the Plan and Build order tables
    pub fn card(ui: &mut Ui, b: &mut Board) {
        section(
            ui,
            b,
            false,
            Head::new("SOURCES", "Sources"),
            |_, _| {},
            |ui, b| {
                let s = crate::read::settings(&b.read);
                Self::switches(ui, b, &s);
                OrdersTable::draw(ui, b, &s);
            },
        );
    }

    /// "Used up at 18:21, tries again at 19:21": the second half while the hour's rest is ahead
    fn used_up_note(at: i64) -> String {
        let (now, zone) = (Timestamp::now(), TimeZone::system());
        let said = When::ends(Timestamp::from_second(at).unwrap_or(now), now, &zone, "at ");
        match When::back(at + 3600, now, &zone, "at ") {
            Some(again) => format!("Used up {said}, tries again {again}"),
            None => format!("Used up {said}"),
        }
    }

    /// The switch grid
    fn switches(ui: &mut Ui, b: &mut Board, s: &Settings) {
        grid(ui, "credit and antigravity", 3, |ui| {
            ui.label(RichText::new("API credit").color(TEXT2));
            Controls::flip(ui, b, "API credit", s.api_credit, |on| {
                Self::on_off("api-credit", on)
            });
            ui.horizontal(|ui| {
                fill(ui);
                match &s.used_up {
                    Ok(Some(at)) => {
                        ui.label(RichText::new(Self::used_up_note(*at)).color(TEXT3));
                    }
                    Ok(None) => {}
                    Err(why) => Self::red_note(ui, why),
                }
                web_link(
                    ui,
                    "Billing",
                    "https://platform.claude.com/settings/billing",
                );
            });
            ui.end_row();
            ui.label(RichText::new("Antigravity").color(TEXT2));
            Controls::flip(ui, b, "antigravity", s.antigravity_on, |on| {
                Self::on_off("antigravity", on)
            });
            ui.horizontal(|ui| {
                fill(ui);
                match (&s.antigravity_until, Self::back(s, "at ")) {
                    (Err(why), _) => Self::red_note(ui, why),
                    (Ok(_), Some(when)) => {
                        ui.label(RichText::new(format!("Out of quota, back {when}")).color(TEXT3));
                    }
                    (Ok(_), None) => {}
                }
                if quota::link(ui, &quota_of(&b.read)) {
                    b.read_quota(); // the popup opened: the quota is read now
                }
            });
            ui.end_row();
        });
    }
}

#[cfg(test)]
#[path = "tests/sources.rs"]
mod tests;
