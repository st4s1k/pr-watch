use super::found::Found;
use super::priority::LaneRow;
use super::Queue;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::cmds::told::Told;
use crate::control::{refused, tag_of};
use crate::error::IoAt;
use crate::reader::doctors::{LANES, RUNNERS};
use crate::reader::items::Priority;
use crate::Error;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Vip<'a>(pub &'a Queue);

impl Vip<'_> {
    fn file(&self, id: &str) -> Option<PathBuf> {
        let name = LANES[..RUNNERS].iter().find(|l| l.0 == id)?.1;
        let moved = fs::read_to_string(DevHome::of(&self.0.tools).join("state/.lane-ids"))
            .is_ok_and(|t| !t.is_empty());
        Some(
            DevHome::of(&self.0.tools)
                .join("state")
                .join(format!("vip-{}.json", if moved { id } else { name })),
        )
    }

    pub(crate) fn marks(&self, id: &str) -> Vec<Value> {
        let text = self
            .file(id)
            .and_then(|f| fs::read_to_string(f).ok())
            .unwrap_or_default();
        let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        marks
            .into_iter()
            .filter(|m| m["item"].is_string())
            .collect()
    }

    fn save(&self, id: &str, list: &[Value]) -> Result<(), Error> {
        let Some(file) = self.file(id) else {
            return Ok(());
        };
        let wrote = if list.is_empty() {
            fs::remove_file(&file)
        } else {
            fs::write(
                &file,
                format!("{}\n", serde_json::to_string(list).expect("marks write")),
            )
        };
        wrote.at(file.display().to_string())
    }

    fn unmark(&self, id: &str, name: &str) -> Result<(), Error> {
        let list = self.marks(id);
        let left: Vec<Value> = list.iter().filter(|m| m["item"] != name).cloned().collect();
        if left.len() == list.len() {
            Ok(())
        } else {
            self.save(id, &left)
        }
    }


    fn find_item(&self, name: &str, args: &[String]) -> Result<(LaneRow, Found), Told> {
        let [word, rest @ ..] = args else {
            return Err(Vip::usage(name));
        };
        if rest.is_empty() {
            return Err(Vip::usage(name));
        }
        let Some(lane) = Priority::lane_of(word) else {
            let names: Vec<&str> = LANES[..RUNNERS].iter().map(|l| l.1).collect();
            return Err(refused(format!(
                "no build loop {word}: {}",
                names.join(", ")
            )));
        };
        Priority::resolve(self.0, lane, &rest.join(" ")).map(|hit| (lane, hit))
    }

    fn usage(name: &str) -> Told {
        let way = if name == "vip-move" { " up|down" } else { "" };
        Told::failed(2, format!("usage: prw-dev run {name} <queue|bugs|testfix|tools|refactor> <item name or title start>{way}"))
    }

    pub fn shift(&self, args: &[String]) -> Told {
        let Some((way, rest)) = args
            .split_last()
            .filter(|(w, _)| *w == "up" || *w == "down")
        else {
            return Vip::usage("vip-move");
        };
        let ((id, state, _), hit) = match self.find_item("vip-move", rest) {
            Ok(found) => found,
            Err(why) => return why,
        };
        let mut list = self.marks(id);
        let queued: Vec<String> = self
            .0
            .items_in("queued", id)
            .into_iter()
            .map(|i| i.name)
            .collect();
        let live: Vec<usize> = (0..list.len())
            .filter(|&n| queued.iter().any(|name| list[n]["item"] == name.as_str()))
            .collect();
        let Some(at) = live
            .iter()
            .position(|&n| list[n]["item"] == hit.name.as_str())
        else {
            return refused(format!("\"{}\" is not VIP", hit.title));
        };
        let up = *way == "up";
        let Some(&other) =
            if up { at.checked_sub(1) } else { Some(at + 1) }.and_then(|n| live.get(n))
        else {
            return refused(format!(
                "\"{}\" is already {}",
                hit.title,
                if up { "first" } else { "last" }
            ));
        };
        list.swap(live[at], other);
        if let Err(why) = self.save(id, &list) {
            return Told::failed(1, why.to_string());
        }
        files::say(
            &self.0.tools,
            &format!("{}VIP moved {way}: {} (by you)", tag_of(state), hit.title),
        );
        Told::said(format!(
            "\"{}\" is now VIP {} of {}\n",
            hit.title,
            if up { at } else { at + 2 },
            live.len()
        ))
    }

    pub fn on(&self, args: &[String], who: &str, at: &str) -> Told {
        let ((id, state, label), hit) = match self.find_item("vip", args) {
            Ok(found) => found,
            Err(why) => return why,
        };
        let mut list = self.marks(id);
        if list.iter().any(|m| m["item"] == hit.name.as_str()) {
            return Told::said(format!("\"{}\" is already VIP\n", hit.title));
        }
        let queued: Vec<String> = self
            .0
            .items_in("queued", id)
            .into_iter()
            .map(|i| i.name)
            .collect();
        let older: Vec<&Value> = list
            .iter()
            .filter(|m| queued.iter().any(|n| m["item"] == n.as_str()))
            .collect();
        let place = match older.last() {
            Some(last) => format!(
                "after \"{}\" (VIP {n} of {n})",
                last["title"].as_str().unwrap_or(""),
                n = older.len() + 1
            ),
            None => "first".to_string(),
        };
        list.push(json!({"item": hit.name, "title": hit.title, "who": who, "at": at}));
        if let Err(why) = self.save(id, &list) {
            return Told::failed(1, why.to_string());
        }
        files::say(
            &self.0.tools,
            &format!("{}VIP: {} (by {who})", tag_of(state), hit.title),
        );
        Told::said(format!(
            "{label} builds \"{}\" {place}, past Bugs; the gate and your Pause still hold it\n",
            hit.title
        ))
    }

    pub fn off(&self, args: &[String]) -> Told {
        let ((id, state, _), hit) = match self.find_item("unvip", args) {
            Ok(found) => found,
            Err(why) => return why,
        };
        let list = self.marks(id);
        if !list.iter().any(|m| m["item"] == hit.name.as_str()) {
            return refused(format!("\"{}\" is not VIP", hit.title));
        }
        if let Err(why) = self.unmark(id, &hit.name) {
            return Told::failed(1, why.to_string());
        }
        files::say(
            &self.0.tools,
            &format!("{}un-VIP: {} (by you)", tag_of(state), hit.title),
        );
        Told::said(format!("\"{}\" is no longer VIP\n", hit.title))
    }

    pub fn main(tools: &Path, args: &[String]) -> Told {
        let q = Queue::at(tools);
        let vip = Vip(&q);
        match args.split_first() {
            Some((name, rest)) if name == "unvip" => vip.off(rest),
            Some((name, rest)) if name == "vip-move" => vip.shift(rest),
            Some((_, rest)) => vip.on(
                rest,
                &std::env::var("QUEUE_BY")
                    .ok()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "you".into()),
                &Queue::iso_now(),
            ),
            None => Vip::usage("vip"),
        }
    }
}
