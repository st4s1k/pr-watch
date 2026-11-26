use super::sleep::DRIFT;

pub const DARK_FILE: &str = ".mac-dark";
const MOST: i64 = 300;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dark {
    pub at: i64,
    pub slept: i64,
    pub dark: i64,
}

impl Dark {
    pub fn in_pmset(systemstate: &str) -> bool {
        let line = systemstate
            .lines()
            .find(|l| l.contains("Capabilities are:"));
        line.is_some_and(|l| {
            !l.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == "Graphics")
        })
    }

    pub fn of(text: &str) -> Option<Dark> {
        let words: Vec<&str> = text.trim().split(' ').collect();
        let [at, slept, dark] = words[..] else {
            return None;
        };
        let whole = |word: &str| {
            word.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| word.parse::<i64>().ok())
                .flatten()
        };
        Some(Dark {
            at: whole(at)?,
            slept: whole(slept)?,
            dark: whole(dark)?,
        })
    }

    pub fn text(&self) -> String {
        format!("{} {} {}\n", self.at, self.slept, self.dark)
    }

    pub fn next(old: Option<Dark>, at: i64, slept: i64, dark: bool) -> Dark {
        let Some(old) = old.filter(|old| old.slept <= slept + DRIFT) else {
            return Dark { at, slept, dark: 0 };
        };
        let awake = at - old.at - (slept - old.slept).max(0);
        Dark {
            at,
            slept: slept.max(old.slept),
            dark: old.dark + if dark { awake.clamp(0, MOST) } else { 0 },
        }
    }
}

#[cfg(test)]
#[path = "tests/dark.rs"]
mod tests;
