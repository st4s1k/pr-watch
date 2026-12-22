use prw_pr::rangediff::Compared;
use prw_types::footer::Footer;

use crate::rebase::Rebase;

pub const GITHUB_COMMENT_MAX: usize = 65_536;

pub const MARKER: &str = "<!-- pr-watch:rebase -->";

pub enum Why {
    Main,
    Merged(prw_types::PrNumber),
    Squashed(prw_types::PrNumber),
    Moved(prw_types::PrNumber),
}

impl Why {
    pub fn words(&self, base: &str, onto: &str, was: &str, now: &str) -> String {
        let (onto, was, now) = (Rebase::short(onto), Rebase::short(was), Rebase::short(now));
        match self {
            Why::Merged(number) | Why::Squashed(number) => {
                format!("#{number} merged; rebased on {base} `{onto}`: new head {now} (was {was}).")
            }
            Why::Moved(number) => {
                format!("Rebased on #{number} `{onto}`: new head {now} (was {was}).")
            }
            Why::Main => format!("Rebased on {base} {onto}: new head {now} (was {was})."),
        }
    }

    fn code(text: &str) -> String {
        let longest = text
            .split(|c| c != '`')
            .map(str::len)
            .max()
            .unwrap_or_default();
        let fence = "`".repeat(longest + 1);
        if longest == 0 {
            format!("{fence}{text}{fence}")
        } else {
            format!("{fence} {text} {fence}")
        }
    }

    fn overflow(kept: usize, left: usize) -> String {
        let noun = if left == 1 { "file" } else { "files" };
        if kept == 0 {
            format!("{left} {noun} that GitHub's comment size leaves no room for")
        } else {
            format!(" and {left} {noun} that GitHub's comment size leaves no room for")
        }
    }

    pub fn patches(&self, compared: &Compared) -> String {
        self.patches_in(compared, GITHUB_COMMENT_MAX)
    }

    fn patches_in(&self, compared: &Compared, room: usize) -> String {
        match (compared.same, compared.files.as_slice()) {
            (Some(true), _) if matches!(self, Why::Main) => {
                "The changes are the same; only the base moved.".into()
            }
            (Some(true), _) => "This PR's diff is unchanged.".into(),
            (None, _) => "The changes could not be compared with the ones before the rebase: \
                worth a second look."
                .into(),
            (Some(false), []) => "The rebase changed the patches: worth a second look.".into(),
            (Some(false), files) => {
                const PREFIX: &str = "The rebase changed the patches in ";
                const SUFFIX: &str = ": worth a second look.";
                let coded: Vec<String> = files.iter().map(|file| Self::code(file)).collect();
                let mut used = PREFIX.chars().count() + SUFFIX.chars().count();
                let mut kept = 0;
                for name in &coded {
                    let sep = if kept == 0 { 0 } else { 2 };
                    let next_used = used + sep + name.chars().count();
                    let left = coded.len() - (kept + 1);
                    let tail = if left == 0 {
                        0
                    } else {
                        Self::overflow(kept + 1, left).chars().count()
                    };
                    if next_used + tail <= room {
                        used = next_used;
                        kept += 1;
                    } else {
                        break;
                    }
                }
                let left = coded.len() - kept;
                let tail = if left == 0 {
                    String::new()
                } else {
                    Self::overflow(kept, left)
                };
                format!("{PREFIX}{}{tail}{SUFFIX}", coded[..kept].join(", "))
            }
        }
    }

    pub fn comment(&self, words: &str, compared: &Compared, check: &str) -> String {
        let overhead = Footer::Short
            .add(&Self::text(words, "x", check))
            .chars()
            .count()
            - 1;
        let room = GITHUB_COMMENT_MAX.saturating_sub(overhead);
        let patches = self.patches_in(compared, room);
        Footer::Short.add(&Self::text(words, &patches, check))
    }

    pub fn session_line(
        &self,
        key: &str,
        base: &str,
        onto: &str,
        now: &str,
        compared: &Compared,
    ) -> String {
        let (onto, now) = (Rebase::short(onto), Rebase::short(now));
        let moved = match self {
            Why::Merged(number) => {
                format!("#{number} merged: base set to {base}, rebased onto {onto}")
            }
            Why::Squashed(number) => format!("#{number} merged: rebased onto {base} {onto}"),
            Why::Moved(number) => format!("rebased onto #{number} {onto}"),
            Why::Main => format!("rebased onto {base} {onto}"),
        };
        let patches = match (compared.same, compared.files.as_slice()) {
            (Some(true), _) => "patches unchanged".to_string(),
            (None, _) => "patches not compared".to_string(),
            (Some(false), []) => "patches changed".to_string(),
            (Some(false), files) => format!("patches changed in {}", files.join(", ")),
        };
        format!("PR Watch: {key} {moved}, new head {now}, {patches}")
    }

    pub fn text(words: &str, patches: &str, check: &str) -> String {
        let after = if check.is_empty() {
            String::new()
        } else {
            format!("\n{} passed after the rebase.", Self::code(check))
        };
        format!("{MARKER}\n{words}\n{patches}{after}")
    }
}

#[cfg(test)]
#[path = "tests/note.rs"]
mod tests;
