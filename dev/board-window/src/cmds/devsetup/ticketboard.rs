// The part `ticketboard`: this Mac pointed at the ticket board in the clone's dev/ticketboard, a tool of its own, local and
// never shipped (the maintainer, 2026-11-22: "keep it local"). Three things, each said in one line ("there" when already
// right). The skill link. The marketplace in settings.json. The marketplace Claude Code has noted. The board's program and
// its link in ~/.local/bin come in part 2 of the item.
use super::Setup;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

/// The marketplace of the board's plugin
const MARKET: &str = "ticket-tools";

/// The ticket board on this Mac, as one type
pub struct TicketBoard;

impl TicketBoard {
    pub fn ensure(s: &mut Setup) {
        Self::ensure_at(s, &Setup::home());
    }

    /// The three things, for the Claude Code files under `home`
    fn ensure_at(s: &Setup, home: &Path) {
        let plugin = s.repo.join("dev/ticketboard");
        println!("The ticket board, in {}", plugin.display());
        let folder = plugin.to_string_lossy().into_owned();
        Self::link_skill(s, &home.join(".claude/skills/ticketboard"), &plugin.join("ticketboard"));
        Self::rewrite(s, &home.join(".claude/settings.json"), true, |v| Self::put_in_settings(v, &folder));
        Self::rewrite(s, &home.join(".claude/plugins/known_marketplaces.json"), false, |v| Self::put_in_known(v, &folder));
    }

    /// ~/.claude/skills/ticketboard a link to the plugin's folder; a link elsewhere is replaced, a real folder is left and named
    fn link_skill(s: &Setup, link: &Path, target: &Path) {
        let (l, t) = (link.display(), target.display());
        if link.is_symlink() && fs::read_link(link).is_ok_and(|to| to == target) {
            s.say(format!("skill: {l} -> {t}: there"));
        } else if link.symlink_metadata().is_ok() && !link.is_symlink() {
            s.say(format!("skill: {l} is a folder, no link: left as it is"));
        } else {
            let _ = fs::create_dir_all(link.parent().unwrap_or(link));
            let _ = fs::remove_file(link); // a link that points elsewhere
            match symlink(target, link) {
                Ok(()) => s.say(format!("skill: {l} -> {t} (a Claude Code session loads it at its next reload)")),
                Err(why) => s.say(format!("skill: {l} not linked: {why}")),
            }
        }
    }

    /// settings.json: the marketplace's source a directory, the plugin's folder; its other keys stay
    fn put_in_settings(settings: &mut Value, folder: &str) {
        if !settings.is_object() {
            *settings = json!({});
        }
        let slot = settings.as_object_mut().expect("an object").entry("extraKnownMarketplaces").or_insert_with(|| json!({}));
        if !slot.is_object() {
            *slot = json!({});
        }
        slot[MARKET] = json!({"source": {"source": "directory", "path": folder}});
    }

    /// known_marketplaces.json: only a marketplace Claude Code has noted gets the folder; its other keys stay
    fn put_in_known(known: &mut Value, folder: &str) {
        let Some(entry) = known.get_mut(MARKET).and_then(Value::as_object_mut) else { return };
        entry.insert("source".into(), json!({"source": "directory", "path": folder}));
        entry.insert("installLocation".into(), json!(folder));
    }

    /// One JSON file changed by `change`, written (tmp file, then rename) only when it came out different. A file that is
    /// not there is made when `make` says so; a file that does not read as JSON is left as it is
    fn rewrite(s: &Setup, file: &Path, make: bool, change: impl FnOnce(&mut Value)) {
        let f = file.display();
        let mut json = match fs::read_to_string(file) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(json) => json,
                Err(_) => return s.say(format!("{f} does not read as JSON: left as it is")),
            },
            Err(_) if make => json!({}),
            Err(_) => return s.say(format!("{f}: not there, nothing to change")),
        };
        let before = json.clone();
        change(&mut json);
        if json == before {
            return s.say(format!("{f}: there"));
        }
        let tmp = file.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&json).unwrap_or_default() + "\n";
        if fs::write(&tmp, text).and_then(|()| fs::rename(&tmp, file)).is_ok() {
            s.say(format!("{f}: written, {MARKET} at the plugin's folder"));
        } else {
            s.say(format!("{f}: not written"));
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketboard.rs"]
mod tests;
