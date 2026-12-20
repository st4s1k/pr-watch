use super::pairs::Pairs;
use super::text::{from_text, slug, text_of};
use super::Queue;
use crate::reader::items::{dots_off, Item};
use crate::reader::parts::{join_parts, lines_of, list_line, need_of, split_parts};
use crate::Error;
use std::collections::HashSet;
use std::fmt::Write as _;

#[derive(Clone)]
pub struct Fold {
    pub(crate) pairs: Pairs,
}

impl Fold {
    pub(crate) fn in_needs_order(parts: &[Item]) -> Vec<usize> {
        fn place(parts: &[Item], at: usize, order: &mut Vec<usize>, seen: &mut Vec<bool>) {
            if std::mem::replace(&mut seen[at], true) {
                return;
            }
            for need in &parts[at].needs {
                if let Some(owner) = parts.iter().position(|p| p.id == need_of(need).0) {
                    place(parts, owner, order, seen);
                }
            }
            order.push(at);
        }
        let (mut order, mut seen) = (vec![], vec![false; parts.len()]);
        for at in 0..parts.len() {
            place(parts, at, &mut order, &mut seen);
        }
        order
    }

    pub(crate) fn no_parts_line(text: &str) -> String {
        text.lines()
            .filter(|l| !(l.starts_with("Built in ") && l.contains(" parts")))
            .fold(String::new(), |mut out, l| {
                let _ = writeln!(out, "{l}");
                out
            })
    }

    fn fold_parts(how: &str, title: &str, md: &str) -> Result<Vec<String>, Error> {
        let parts = split_parts(md);
        if parts.len() < 2 {
            return Err(Error::Refused(format!(
                "queuedir {how}: '{title}' has no fold parts (lines 'Part 2', 'Part 3'...); its own Part sections and joined 'New part' blocks are its text: use queuedir replace with the whole text"
            )));
        }
        Ok(parts)
    }

    pub(crate) fn part_index(id: &str, part: &str, total: usize) -> Result<usize, Error> {
        let n = (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<usize>().ok())
            .flatten()
            .filter(|&n| n >= 1 && n <= total);
        n.map(|n| n - 1).ok_or_else(|| {
            Error::Refused(format!("{id}: no part '{part}' (its parts: 1..={total})"))
        })
    }

    pub fn replace(
        &self,
        q: &Queue,
        lane: &str,
        name: &str,
        text: &str,
        state: &str,
    ) -> Result<(), Error> {
        let rel = q.pair_at(state, lane, name)?;
        let legacy = q.pairs.named_by(&rel);
        let old = q.pairs.read(&rel)?;
        let headed = if Queue::is_titled(text) {
            text.to_string()
        } else {
            text_of(&old, "") + text
        };
        let got = from_text(name, lane, &headed, &q.titles_of(lane))?;
        if let Some(fault) = q.part_fault_of(&got.item.needs) {
            return Err(Error::Refused(format!("{name}: {fault}")));
        }
        let item = Item {
            queued: got.item.queued.or(old.queued),
            valuable: got.item.valuable.or(old.valuable),
            later_by: got.item.later_by.or(old.later_by),
            parked: got.item.parked.or(old.parked),
            cut: got.item.cut.or(old.cut),
            done: got.item.done.or(old.done),
            group: old.group,
            priority: old.priority,
            priority_by: old.priority_by,
            vip: old.vip,
            steps: old.steps,
            ..got.item
        };
        self.pairs.write_pair(state, &item, &got.md)?;
        self.remove_legacy(&item.id, &legacy);
        Ok(())
    }

    fn remove_legacy(&self, id: &str, legacy: &[String]) {
        let keep = Pairs::md_rel(id);
        for path in legacy {
            if path != &keep {
                let _ = std::fs::remove_file(self.pairs.root.join(path));
            }
        }
    }

    pub fn replace_part(
        &self,
        q: &Queue,
        lane: &str,
        name: &str,
        part: &str,
        text: &str,
        state: &str,
    ) -> Result<(), Error> {
        let rel = q.pair_at(state, lane, name)?;
        let legacy = q.pairs.named_by(&rel);
        let old = q.pairs.read(&rel)?;
        let mut parts = Self::fold_parts("replace-part", &old.title, &q.pairs.md(&old))?;
        let at = Self::part_index(&old.id, part, parts.len())?;
        parts[at] = text.to_string();
        q.pairs.write_pair(state, &old, &join_parts(&parts))?;
        self.remove_legacy(&old.id, &legacy);
        Ok(())
    }

    pub fn drop_part(
        &self,
        q: &Queue,
        lane: &str,
        name: &str,
        part: &str,
        state: &str,
    ) -> Result<(), Error> {
        let rel = q.pair_at(state, lane, name)?;
        let legacy = q.pairs.named_by(&rel);
        let old = q.pairs.read(&rel)?;
        let md = q.pairs.md(&old);
        let mut parts = Self::fold_parts("drop-part", &old.title, &md)?;
        let old_len = parts.len();
        let at = Self::part_index(&old.id, part, old_len)?;
        parts.remove(at);
        for p in &mut parts {
            *p = Self::no_parts_line(p);
        }
        if !list_line(&md).is_empty() && parts.len() >= 2 {
            let own: Vec<String> = lines_of(&md).into_iter().map(|l| l.words).collect();
            let line = if own.len() == old_len && own.iter().any(|t| !t.is_empty()) {
                let list: Vec<String> = own
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| *i != at)
                    .enumerate()
                    .map(|(n, (_, t))| format!("({}) {t}", n + 1))
                    .collect();
                format!("Built in {} parts: {}.\n", parts.len(), list.join("; "))
            } else {
                format!("Built in {} parts.\n", parts.len())
            };
            parts[0].push_str(&line);
        }
        q.pairs.write_pair(state, &old, &join_parts(&parts))?;
        self.remove_legacy(&old.id, &legacy);
        Ok(())
    }

    pub fn fold(
        &self,
        q: &Queue,
        lane: &str,
        size: &str,
        title: &str,
        ids: &[&str],
    ) -> Result<String, Error> {
        if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(Error::Refused("fold: an item named twice".to_string()));
        }
        let asked = ids
            .iter()
            .map(|id| q.pairs.read(&Pairs::rel_of("queued", lane, id)))
            .collect::<Result<Vec<_>, _>>()?;
        let parts: Vec<Item> = Self::in_needs_order(&asked)
            .into_iter()
            .map(|at| asked[at].clone())
            .collect();
        if let Some(building) = parts.iter().find(|p| q.is_building(lane, &p.title)) {
            return Err(Error::Refused(format!(
                "{}: building now, fold it after the build ends",
                building.id
            )));
        }
        let id = q.fresh_id(&slug(title));
        let joined = |key: fn(&Item) -> Vec<String>| parts.iter().flat_map(key).collect::<Vec<_>>();
        let mut needs: Vec<String> = vec![];
        for need in joined(|p| p.needs.clone())
            .into_iter()
            .filter(|n| !ids.contains(&need_of(n).0))
        {
            if !needs.contains(&need) {
                needs.push(need);
            }
        }
        let size = serde_json::from_value(serde_json::json!(size))
            .map_err(|e| Error::Unread(format!("{}: {e}", Pairs::rel_of("queued", lane, &id))))?;
        let top = parts
            .iter()
            .max_by_key(|p| (p.priority(), p.priority_by.as_deref() == Some("maintainer")))
            .map(|p| p.clone().modern());
        let made = Item {
            id: id.clone(),
            title: title.to_string(),
            size,
            kind: parts[0].kind.clone(),
            lane: lane.to_string(),
            queued: parts.iter().filter_map(|p| p.queued.clone()).min(),
            retry: None,
            confirmed: joined(|p| p.confirmed.clone()),
            waits: joined(|p| p.waits.clone()),
            needs,
            group: None,
            steps: parts.iter().flat_map(|p| p.steps.clone()).collect(),
            valuable: None,
            later_by: None,
            parked: None,
            cut: None,
            done: None,
            priority: top.as_ref().and_then(|p| p.priority),
            priority_by: top.and_then(|p| p.priority_by),
            vip: None,
            legacy_content: vec![],
        };
        let merged = self.merged_md(&parts);
        q.pairs.write_pair("queued", &made, &merged)?;
        for part in ids {
            q.pairs.delete(&Pairs::rel_of("queued", lane, part));
        }
        q.retarget(ids, Some(&id), &format!("folded into {title}"));
        q.say(&format!(
            "{lane}: folded {} items into {title} by {}",
            ids.len(),
            Queue::by()
        ));
        Ok(id)
    }

    fn merged_md(&self, parts: &[Item]) -> String {
        let mut titles: Vec<String> = vec![];
        let mut segments: Vec<String> = vec![];
        for p in parts {
            let md = self.pairs.md(p);
            let mut segs = split_parts(&md);
            if segs.is_empty() {
                segs.push(String::new());
            }
            let own: Vec<String> = lines_of(&md).into_iter().map(|l| l.words).collect();
            if segs.len() > 1 && own.len() == segs.len() {
                titles.extend(own);
            } else {
                titles.extend((0..segs.len()).map(|_| dots_off(&p.title)));
            }
            for s in segs {
                segments.push(Self::no_parts_line(&s));
            }
        }
        let list: Vec<String> = titles
            .iter()
            .enumerate()
            .map(|(i, t)| format!("({}) {t}", i + 1))
            .collect();
        let line = format!("Built in {} parts: {}.\n", titles.len(), list.join("; "));
        if let Some(first) = segments.first_mut() {
            first.push_str(&line);
        }
        join_parts(&segments)
    }
}
