use prw_core::githost::{ReviewEvent, Thread};
use prw_pr::mustupdate::MustUpdate;
use prw_pr::readat::ReadAt;
use prw_types::failure::{refused, Failure};

const OURS: [&str; 3] = ["spec", "standards", "still open"];
const OTHERS: &str = "other reviewers";
const COUNTS: [&str; 10] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

pub struct EndLocalSnap {
    pub claim_head: String,
    pub plan_empty: bool,
    pub level_refusal: Option<String>,
}

pub struct EndHostSnap {
    pub verdict: String,
    pub note: Option<String>,
    pub threads: Vec<Thread>,
    pub to_default: bool,
    pub must_update: Option<MustUpdate>,
    pub me: String,
}

pub struct EndPassRule;

impl EndPassRule {
    pub fn validate_ask(no_mark: bool, verdict: &str, has_note: bool) -> Result<(), Failure> {
        if no_mark && (verdict != "none" || has_note) {
            return Err(refused(
                "--no-mark ends a pass early: it takes no verdict and no note",
            ));
        }
        Ok(())
    }

    pub fn decide_ask_state(
        key: &str,
        same: bool,
        ending_exists: bool,
        ending_failed: bool,
    ) -> Result<bool, Failure> {
        match (ending_exists, same, ending_failed) {
            (false, _, _) | (true, false, true) => Ok(true),
            (true, false, false) => Err(refused(format!(
                "{key}: the end is posting with its first ask: wait for it, then end again"
            ))),
            (true, true, _) => Ok(false),
        }
    }

    pub fn check_local_ready(read: &ReadAt<EndLocalSnap>, key: &str) -> Result<(), Failure> {
        let snap = &read.value;
        let asked_head = read.head_str();
        if asked_head != snap.claim_head {
            return Err(refused(format!(
                "{key}: this pass read {}, not {asked_head}: end it with --head {}, or start a new pass for the new head",
                snap.claim_head, snap.claim_head
            )));
        }
        if snap.plan_empty {
            return Err(refused(
                "record what this pass checked first: pr-watch review ask/answer, or pr-watch review limit",
            ));
        }
        if let Some(why) = &snap.level_refusal {
            return Err(refused(why.clone()));
        }
        Ok(())
    }

    pub fn check_host_ready(read: &ReadAt<EndHostSnap>, key: &str) -> Result<(), Failure> {
        let snap = &read.value;
        if snap.verdict == "approve" {
            if let Some(note) = snap.note.as_deref() {
                if Self::holds_approval(Some(note), &snap.threads) {
                    return Err(refused(format!(
                        "{key}: the note lists an open ask: it holds the approval: end with --verdict comment; another reviewer's question goes under Other reviewers"
                    )));
                }
            }
            if !snap.to_default {
                return Err(refused(Self::off_default(key)));
            }
            if let Some(why) = snap.must_update {
                return Err(refused(Self::update_first(key, why)));
            }
        }
        if snap.verdict == "request" && Thread::only_existing(&snap.threads, &snap.me) {
            return Err(refused(format!(
                "{key}: every open finding of yours is Already there and holds no approval: end with --verdict comment, or approve while Approve by itself is on"
            )));
        }
        if snap.verdict == "request" && snap.to_default && Self::only_title_open(snap) {
            return Err(refused(format!(
                "{key}: an ask on the title holds nothing: end with --verdict comment, or approve while Approve by itself is on"
            )));
        }
        Ok(())
    }

    pub fn needs_base(verdict: &str, note: Option<&str>) -> bool {
        match verdict {
            "approve" => true,
            "request" => note.is_some_and(Self::only_title),
            _ => false,
        }
    }

    fn only_title_open(snap: &EndHostSnap) -> bool {
        let note = snap.note.as_deref();
        note.is_some_and(Self::only_title)
            && !Self::holds_approval(note, &snap.threads)
            && !Thread::any_open(&snap.threads, &snap.me)
    }

    fn only_title(note: &str) -> bool {
        let first = Self::without_head_line(note.trim())
            .lines()
            .next()
            .unwrap_or_default()
            .replace(['*', '_'], "")
            .to_lowercase();
        let first = first.trim();
        let words: Vec<&str> = first
            .strip_suffix('.')
            .unwrap_or(first)
            .split_whitespace()
            .collect();
        matches!(
            words.as_slice(),
            [count, "ask" | "asks", "on", "the", "title" | "description"]
                if COUNTS.contains(count) || count.parse::<u32>().is_ok()
        )
    }

    pub fn off_default(key: &str) -> String {
        format!("{key}: Base is not the default branch: no approval: end with --verdict comment")
    }

    fn update_first(key: &str, why: MustUpdate) -> String {
        format!(
            "{key}: the branch {}: no approval before it is updated: end with --verdict comment and say so in the note",
            why.words()
        )
    }

    pub fn event(verdict: &str) -> Option<ReviewEvent> {
        match verdict {
            "comment" => Some(ReviewEvent::Comment),
            "approve" => Some(ReviewEvent::Approve),
            _ => None,
        }
    }

    pub fn is_open_ending(last: &str, since: i64, abandoned: i64, now: i64) -> bool {
        matches!(last, "end" | "fail") || since + abandoned < now
    }

    pub fn no_approval(
        comments_only: bool,
        level_no_approval: Option<&'static str>,
        verdict: &str,
        to_default: bool,
    ) -> Option<&'static str> {
        if verdict != "comment" {
            return None;
        }
        if !comments_only && !to_default {
            return Some("Base is not the default branch: no approval");
        }
        level_no_approval
    }

    pub fn holds_approval(note: Option<&str>, threads: &[Thread]) -> bool {
        note.is_some_and(|text| Self::lists(&Self::without_resolved(text, threads), &OURS))
    }

    pub fn lists(text: &str, heads: &[&str]) -> bool {
        text.lines().any(|line| {
            let plain = line.trim_start_matches(['*', '#', '_', ' ']).to_lowercase();
            heads
                .iter()
                .filter_map(|head| plain.strip_prefix(head))
                .any(|rest| {
                    let rest = rest.trim_matches(['*', '_', ' ']);
                    rest.is_empty() || rest.starts_with(':')
                })
        })
    }

    pub fn note_body(head: &str, threads: &[Thread], me: &str, text: &str) -> String {
        let text = Self::without_resolved(text, threads);
        let open = Thread::any_open(threads, me)
            || Self::lists(&text, &OURS)
            || Self::lists(&text, &[OTHERS]);
        Self::framed(head, open, &text)
    }

    pub fn without_resolved(text: &str, threads: &[Thread]) -> String {
        let is_head = |line: &str| Self::lists(line, &OURS) || Self::lists(line, &[OTHERS]);
        let mut kept: Vec<&str> = Vec::new();
        let mut head: Option<(usize, bool)> = None;
        let emptied = |kept: &mut Vec<&str>, head: Option<(usize, bool)>| {
            if let Some((at, true)) = head {
                if kept[at + 1..].iter().all(|line| line.trim().is_empty()) {
                    kept.truncate(at);
                }
            }
        };
        for line in text.lines() {
            if is_head(line) {
                emptied(&mut kept, head);
                head = Some((kept.len(), false));
            } else if Thread::all_resolved(threads, line) {
                if let Some((_, lost)) = head.as_mut() {
                    *lost = true;
                }
                continue;
            }
            kept.push(line);
        }
        emptied(&mut kept, head);
        kept.join("\n")
    }

    pub fn framed(head: &str, open: bool, text: &str) -> String {
        let short: String = head.chars().take(7).collect();
        let first = if open {
            format!("**Triage: head `{short}`.**")
        } else {
            format!("**Triage: head `{short}`.** Nothing outstanding.")
        };
        let text = Self::without_head_line(text.trim());
        let text = if open {
            text
        } else {
            text.strip_prefix("Nothing outstanding.")
                .map_or(text, str::trim_start)
        };
        match text {
            "" => first,
            under => format!("{first}\n\n{under}"),
        }
    }

    pub fn without_head_line(text: &str) -> &str {
        let first = text.lines().next().unwrap_or_default();
        let plain = first.trim_start_matches(['*', '_', ' ']).to_lowercase();
        let rest = plain
            .strip_prefix("triage: head")
            .or_else(|| plain.strip_prefix("head"));
        let names_head = rest.is_some_and(|rest| {
            rest.trim_start_matches([':', ' ', '*', '_'])
                .starts_with(|c: char| c.is_ascii_hexdigit() || c == '`' || c == '[')
                && !rest.starts_with(|c: char| c.is_alphabetic())
        });
        if names_head {
            text.split_once('\n')
                .map_or("", |(_, rest)| rest.trim_start())
        } else {
            text
        }
    }
}

#[cfg(test)]
#[path = "tests/endpass.rs"]
mod tests;
