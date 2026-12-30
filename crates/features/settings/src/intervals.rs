#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub secs: i64,
    pub label: &'static str,
    pub words: &'static str,
}

const CHECK: &[Preset] = &[
    Preset {
        secs: 0,
        label: "Manual",
        words: "Manual: checks only when you press Check now",
    },
    Preset {
        secs: 60,
        label: "1 min",
        words: "1 min between checks",
    },
    Preset {
        secs: 300,
        label: "5 min",
        words: "5 min between checks",
    },
    Preset {
        secs: 900,
        label: "15 min",
        words: "15 min between checks",
    },
    Preset {
        secs: 1800,
        label: "30 min",
        words: "30 min between checks",
    },
    Preset {
        secs: 3600,
        label: "1 h",
        words: "1 h between checks",
    },
];
const AFTER: &[Preset] = &[
    Preset {
        secs: 0,
        label: "Manual",
        words: "Manual: after hours only Check now checks",
    },
    Preset {
        secs: 60,
        label: "1 min",
        words: "1 min between checks",
    },
    Preset {
        secs: 300,
        label: "5 min",
        words: "5 min between checks",
    },
    Preset {
        secs: 900,
        label: "15 min",
        words: "15 min between checks",
    },
    Preset {
        secs: 1800,
        label: "30 min",
        words: "30 min between checks",
    },
    Preset {
        secs: 3600,
        label: "1 h",
        words: "1 h between checks",
    },
];
const WAIT: &[Preset] = &[
    Preset {
        secs: 0,
        label: "Off",
        words: "Off: always smallest first",
    },
    Preset {
        secs: 300,
        label: "5 min",
        words: "After 5 minutes",
    },
    Preset {
        secs: 900,
        label: "15 min",
        words: "After 15 minutes",
    },
    Preset {
        secs: 1800,
        label: "30 min",
        words: "After 30 minutes",
    },
    Preset {
        secs: 3600,
        label: "1 h",
        words: "After an hour",
    },
];
const UPDATE: &[Preset] = &[
    Preset {
        secs: 0,
        label: "Off",
        words: "Off: no look by itself; Check for updates still works",
    },
    Preset {
        secs: 300,
        label: "5 min",
        words: "Every 5 minutes",
    },
    Preset {
        secs: 1800,
        label: "30 min",
        words: "Every 30 minutes",
    },
    Preset {
        secs: 3600,
        label: "1 h",
        words: "Every hour",
    },
    Preset {
        secs: 21600,
        label: "6 h",
        words: "Every 6 hours",
    },
    Preset {
        secs: 86400,
        label: "1 day",
        words: "Once a day",
    },
];
const MERGED: &[Preset] = &[
    Preset {
        secs: 0,
        label: "Off",
        words: "Off: a PR leaves the page the moment it merges",
    },
    Preset {
        secs: 3600,
        label: "1 h",
        words: "For an hour",
    },
    Preset {
        secs: 21600,
        label: "6 h",
        words: "For 6 hours",
    },
    Preset {
        secs: 43200,
        label: "12 h",
        words: "For 12 hours",
    },
    Preset {
        secs: 86400,
        label: "1 day",
        words: "For a day",
    },
    Preset {
        secs: 259200,
        label: "3 days",
        words: "For 3 days",
    },
    Preset {
        secs: 604800,
        label: "1 week",
        words: "For a week",
    },
];

const SLACK: &[Preset] = &[
    Preset {
        secs: 60,
        label: "1 min",
        words: "1 min between Slack reads",
    },
    Preset {
        secs: 300,
        label: "5 min",
        words: "5 min between Slack reads",
    },
    Preset {
        secs: 900,
        label: "15 min",
        words: "15 min between Slack reads",
    },
    Preset {
        secs: 1800,
        label: "30 min",
        words: "30 min between Slack reads",
    },
    Preset {
        secs: 3600,
        label: "1 h",
        words: "1 h between Slack reads",
    },
];

pub struct Intervals;

impl Intervals {
    pub fn presets(kind: &str) -> &'static [Preset] {
        match kind {
            "check" => CHECK,
            "after" => AFTER,
            "wait" => WAIT,
            "update" => UPDATE,
            "slack" => SLACK,
            _ => MERGED,
        }
    }

    pub fn say(kind: &str, secs: i64) -> String {
        Self::presets(kind)
            .iter()
            .find(|one| one.secs == secs)
            .map_or_else(|| Self::spell(secs), |one| one.label.into())
    }

    pub fn choices(kind: &str, value: &str) -> Vec<[String; 2]> {
        let mut all: Vec<[String; 2]> = Self::presets(kind)
            .iter()
            .map(|one| [one.secs.to_string(), one.label.into()])
            .collect();
        if let Ok(seconds) = value.parse::<i64>() {
            if !Self::presets(kind).iter().any(|one| one.secs == seconds) {
                all.push([value.to_string(), Self::say(kind, seconds)]);
            }
        }
        all
    }

    fn spell(secs: i64) -> String {
        match (secs % 86400, secs % 3600, secs % 60) {
            _ if secs == 86400 => "1 day".into(),
            _ if secs <= 0 => format!("{secs} s"),
            (0, _, _) => format!("{} days", secs / 86400),
            (_, 0, _) => format!("{} h", secs / 3600),
            (_, _, 0) => format!("{} min", secs / 60),
            _ => format!("{secs} s"),
        }
    }
}
