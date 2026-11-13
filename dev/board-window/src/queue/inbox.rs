// The inboxes, where the planners leave old .item files, and what inbox-take does with them (the twin of inbox-take.mjs's take and
// moveInbox): each file becomes one pair in its lane's queue folder, its words unchanged; a file with no Queued line gets one from its
// file's time; the files used go to <inbox>/done/. The counts go in queue.log; a count that does not match removes the pairs made.
use super::checks::{has_queued, trimmed, unbulleted, unreadable};
use super::edits::slug;
use super::pair::{delete_pair, rel_of};
use super::text::{no_dots, title_of_text};
use super::Queue;
use crate::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The inboxes under the tools folder: the folder and the lane (the tools runner has none)
pub(super) const INBOXES: [(&str, &str); 4] = [("inbox", "app"), ("inbox/bugs", "bugs"), ("inbox/tests", "tests"), ("inbox/refactor", "refactor")];

/// The old .item files of an inbox folder, by name: (file name, text)
pub(crate) fn inbox_files(dir: &Path) -> Vec<(String, String)> {
    let mut names: Vec<String> = fs::read_dir(dir).map(|e| e.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect()).unwrap_or_default();
    names.retain(|n| n.ends_with(".item") && !n.starts_with('.'));
    names.sort();
    names.into_iter().filter_map(|n| fs::read_to_string(dir.join(&n)).ok().map(|t| (n, t))).collect()
}

/// What the log calls the lane's queue, or none for a lane with no inbox
fn noun(lane: &str) -> Option<&'static str> {
    Some(match lane {
        "app" => "the app's queue",
        "bugs" => "the bugs' queue",
        "tests" => "the tests' queue",
        "refactor" => "the Refactor queue",
        _ => return None,
    })
}

/// Whether the lane has an inbox
pub fn has_inbox(lane: &str) -> bool {
    noun(lane).is_some()
}

/// A file's time as "YYYY-MM-DD HH:MM", this Mac's time
fn stamp_of(path: &Path) -> String {
    let at = fs::metadata(path).and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
    jiff::Timestamp::try_from(at).unwrap_or_else(|_| jiff::Timestamp::now()).to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string()
}

impl Queue {
    /// The lane's inbox folder
    fn inbox_of(&self, lane: &str) -> PathBuf {
        let dir = INBOXES.iter().find(|(_, l)| *l == lane).map_or("inbox", |(d, _)| d);
        self.tools.join(dir)
    }

    /// Whether the lane's inbox holds an .item file
    pub fn inbox_has_files(&self, lane: &str) -> bool {
        !inbox_files(&self.inbox_of(lane)).is_empty()
    }

    /// The inbox's .item files' texts in file-name order, a "- " before the title dropped, each with its Queued line. A file that cannot
    /// be an item moves to done/<name>.failed with one queue.log line, so it never blocks the others
    fn inbox_texts(&self, lane: &str) -> Vec<String> {
        let dir = self.inbox_of(lane);
        let mut texts = vec![];
        for (name, raw) in inbox_files(&dir) {
            let text = unbulleted(trimmed(&raw));
            let Some(why) = unreadable(&text) else {
                texts.push(if has_queued(&text) { text } else { format!("{}\nQueued: {}", text.trim_end_matches('\n'), stamp_of(&dir.join(&name))) });
                continue;
            };
            let _ = fs::create_dir_all(dir.join("done"));
            let _ = fs::rename(dir.join(&name), dir.join("done").join(format!("{name}.failed")));
            self.say(&format!("not queued: {name}: {why}"));
        }
        texts
    }

    /// The lane's inbox written to its queue folder as pairs, its used files moved to <inbox>/done/; how many pairs. An item whose
    /// title is in the folder already is not written twice. When one is refused the pairs written are taken back, the files stay, and
    /// why not
    pub fn take_inbox(&self, lane: &str) -> Result<usize, Error> {
        let noun = noun(lane).ok_or_else(|| Error::Refused(format!("inbox-take: no inbox for {lane}")))?;
        let have: Vec<String> = self.items_in("queued", lane).iter().map(|f| no_dots(&f.title)).collect();
        let planned: Vec<String> = self.inbox_texts(lane).into_iter().filter(|t| !have.contains(&no_dots(&title_of_text(t)))).collect();
        let written: Vec<String> = planned.iter().filter_map(|t| self.add(lane, &slug(&title_of_text(t)), t).ok()).collect();
        self.say(&format!("inbox of {noun}: {} planned, {} written", planned.len(), written.len()));
        if written.len() != planned.len() {
            for id in &written {
                let state = self.where_is(lane, id, &["queued", "later"]);
                delete_pair(&self.root, &rel_of(state, lane, id));
                let _ = fs::remove_file(self.root.join(format!("items/{id}.md")));
            }
            self.say(&format!("inbox of {noun}: the counts differ: nothing taken"));
            return Err(Error::Failed(format!("inbox-take: {} items planned, the folder did not match: nothing taken", planned.len())));
        }
        let dir = self.inbox_of(lane);
        let files = inbox_files(&dir);
        if !files.is_empty() {
            let _ = fs::create_dir_all(dir.join("done"));
        }
        for (name, _) in files {
            let _ = fs::rename(dir.join(&name), dir.join("done").join(&name));
        }
        Ok(written.len())
    }
}
