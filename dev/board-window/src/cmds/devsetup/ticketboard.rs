use super::Setup;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

const MARKET: &str = "ticket-tools";

pub struct TicketBoard;

impl TicketBoard {
    pub fn ensure(s: &mut Setup) {
        let manifest = s.repo.join("dev/ticketboard/crates/ticketboard/Cargo.toml");
        s.build_release("ticketboard", "program", "ticketboard", &manifest);
        Self::ensure_at(s, &Setup::home());
    }

    fn ensure_at(s: &Setup, home: &Path) {
        let plugin = s.repo.join("dev/ticketboard");
        println!("The ticket board, in {}", plugin.display());
        let folder = plugin.to_string_lossy().into_owned();
        Self::link_bin(
            s,
            &home.join(".local/bin/ticketboard"),
            &plugin.join("crates/ticketboard/target/release/ticketboard"),
        );
        Self::link_skill(
            s,
            &home.join(".claude/skills/ticketboard"),
            &plugin.join("ticketboard"),
        );
        Self::rewrite(s, &home.join(".claude/settings.json"), true, |v| {
            Self::put_in_settings(v, &folder);
        });
        Self::rewrite(
            s,
            &home.join(".claude/plugins/known_marketplaces.json"),
            false,
            |v| Self::put_in_known(v, &folder),
        );
        Self::move_tickets_dir(s, home);
    }

    fn move_tickets_dir(s: &Setup, home: &Path) {
        let old = fs::read_to_string(home.join(".pr-watch/config.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let dir = old
            .as_ref()
            .and_then(|v| v["tickets_dir"].as_str())
            .filter(|dir| !dir.is_empty());
        match dir {
            Some(dir) => Self::rewrite(s, &home.join(".config/ticketboard/config.json"), true, |c| Self::put_tickets_dir(c, dir)),
            None => s.say("config: PR Watch has no tickets_dir to move: the board reads its own config, else ~/tickets"),
        }
    }

    fn put_tickets_dir(config: &mut Value, dir: &str) {
        if !config.is_object() {
            *config = json!({});
        }
        if config["tickets_dir"].as_str().is_none_or(str::is_empty) {
            config["tickets_dir"] = json!(dir);
        }
    }

    fn link_bin(s: &Setup, link: &Path, target: &Path) {
        if Setup::executable(target) {
            Self::link(s, "program", link, target, "");
        } else {
            s.say(format!(
                "program: {} is not built: no link",
                target.display()
            ));
        }
    }

    fn link_skill(s: &Setup, link: &Path, target: &Path) {
        Self::link(
            s,
            "skill",
            link,
            target,
            " (a Claude Code session loads it at its next reload)",
        );
    }

    fn link(s: &Setup, what: &str, link: &Path, target: &Path, note: &str) {
        let (l, t) = (link.display(), target.display());
        if link.is_symlink() && fs::read_link(link).is_ok_and(|to| to == target) {
            s.say(format!("{what}: {l} -> {t}: there"));
        } else if link.symlink_metadata().is_ok() && !link.is_symlink() {
            s.say(format!("{what}: {l} is not a link: left as it is"));
        } else {
            let _ = fs::create_dir_all(link.parent().unwrap_or(link));
            let _ = fs::remove_file(link);
            match symlink(target, link) {
                Ok(()) => s.say(format!("{what}: {l} -> {t}{note}")),
                Err(why) => s.say(format!("{what}: {l} not linked: {why}")),
            }
        }
    }

    fn put_in_settings(settings: &mut Value, folder: &str) {
        if !settings.is_object() {
            *settings = json!({});
        }
        let Some(root) = settings.as_object_mut() else {
            return;
        };
        let slot = root
            .entry("extraKnownMarketplaces")
            .or_insert_with(|| json!({}));
        if !slot.is_object() {
            *slot = json!({});
        }
        slot[MARKET] = json!({"source": {"source": "directory", "path": folder}});
    }

    fn put_in_known(known: &mut Value, folder: &str) {
        let Some(entry) = known.get_mut(MARKET).and_then(Value::as_object_mut) else {
            return;
        };
        entry.insert(
            "source".into(),
            json!({"source": "directory", "path": folder}),
        );
        entry.insert("installLocation".into(), json!(folder));
    }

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
        let _ = fs::create_dir_all(file.parent().unwrap_or(file));
        if fs::write(&tmp, text)
            .and_then(|()| fs::rename(&tmp, file))
            .is_ok()
        {
            s.say(format!("{f}: written"));
        } else {
            s.say(format!("{f}: not written"));
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketboard.rs"]
mod tests;
