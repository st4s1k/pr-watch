use std::cmp::Ordering;
use std::collections::HashMap;

const NAME_WIDTH: usize = 16;
const KB: u64 = 1024;
const FOLDERS: [&str; 2] = ["pr-watch-work.noindex/", "prw-builds/"];
const TOTAL: &str = "All of ours";

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub count: usize,
    pub cpu: f32,
    pub rss: u64,
}

impl Group {
    fn by_cpu(a: &Group, b: &Group) -> Ordering {
        b.cpu.total_cmp(&a.cpu).then_with(|| a.name.cmp(&b.name))
    }

    fn by_memory(a: &Group, b: &Group) -> Ordering {
        b.rss.cmp(&a.rss).then_with(|| a.name.cmp(&b.name))
    }
}

struct Proc {
    cpu: f32,
    rss: u64,
    name: String,
    args: String,
}

impl Proc {
    fn parse(line: &str) -> Option<Proc> {
        let (pid, rest) = Self::peel(line)?;
        let (cpu, rest) = Self::peel(rest)?;
        let (rss, rest) = Self::peel(rest)?;
        pid.parse::<u32>().ok()?;
        let (cpu, rss) = (cpu.parse().ok()?, rss.parse::<u64>().ok()?);
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        let cut = rest
            .char_indices()
            .nth(NAME_WIDTH)
            .map_or(rest.len(), |(i, _)| i);
        let (name, args) = rest.split_at(cut);
        let args = args.trim().to_string();
        let name = match name.trim() {
            n if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) => {
                Self::program(&args)
            }
            n => n.to_string(),
        };
        Some(Proc {
            cpu,
            rss: rss * KB,
            name,
            args,
        })
    }

    fn peel(text: &str) -> Option<(&str, &str)> {
        let text = text.trim_start();
        let end = text.find(' ').unwrap_or(text.len());
        (end > 0).then(|| text.split_at(end))
    }

    fn program(args: &str) -> String {
        let first = args.split(' ').next().unwrap_or_default();
        first.rsplit('/').next().unwrap_or_default().to_string()
    }

    fn folder(&self) -> Option<&str> {
        FOLDERS.iter().find_map(|marker| {
            let from = self.args.find(marker)? + marker.len();
            self.args[from..]
                .split(['/', ' '])
                .next()
                .filter(|f| !f.is_empty())
        })
    }

    fn ours(&self, is_provider: fn(&str) -> bool) -> Option<String> {
        let name = self.name.as_str();
        if name == "cargo" || name == "rustc" {
            Some(
                self.folder()
                    .map_or_else(|| self.name.clone(), |f| format!("{} {f}", self.name)),
            )
        } else if name == "prw-dev" || is_provider(name) {
            Some(self.name.clone())
        } else {
            None
        }
    }
}

pub struct Procs {
    rows: Vec<Proc>,
    is_provider: fn(&str) -> bool,
}

impl Procs {
    pub fn parse(ps: &str, is_provider: fn(&str) -> bool) -> Procs {
        Procs {
            rows: ps.lines().filter_map(Proc::parse).collect(),
            is_provider,
        }
    }

    pub fn cpu(&self) -> f32 {
        self.rows.iter().map(|p| p.cpu).sum()
    }

    pub fn by_cpu(&self, n: usize) -> Vec<Group> {
        Self::top(self.grouped(|p| Some(p.name.clone())), n, Group::by_cpu)
    }

    pub fn rest_by_cpu(&self, n: usize) -> Vec<Group> {
        let is_provider = self.is_provider;
        Self::top(
            self.grouped(|p| p.ours(is_provider).is_none().then(|| p.name.clone())),
            n,
            Group::by_cpu,
        )
    }

    pub fn by_memory(&self, n: usize) -> Vec<Group> {
        Self::top(self.grouped(|p| Some(p.name.clone())), n, Group::by_memory)
    }

    pub fn ours(&self) -> Vec<Group> {
        let is_provider = self.is_provider;
        let rows = Self::top(
            self.grouped(|p| p.ours(is_provider)),
            usize::MAX,
            Group::by_cpu,
        );
        if rows.is_empty() {
            return rows;
        }
        let all = Group {
            name: TOTAL.into(),
            count: rows.iter().map(|g| g.count).sum(),
            cpu: rows.iter().map(|g| g.cpu).sum(),
            rss: rows.iter().map(|g| g.rss).sum(),
        };
        std::iter::once(all).chain(rows).collect()
    }

    pub fn rss_of(&self, name: &str) -> u64 {
        self.rows
            .iter()
            .filter(|p| p.name == name)
            .map(|p| p.rss)
            .sum()
    }

    fn grouped(&self, key: impl Fn(&Proc) -> Option<String>) -> Vec<Group> {
        let mut by: HashMap<String, Group> = HashMap::new();
        for p in &self.rows {
            let Some(name) = key(p) else { continue };
            let g = by.entry(name.clone()).or_insert(Group {
                name,
                count: 0,
                cpu: 0.0,
                rss: 0,
            });
            g.count += 1;
            g.cpu += p.cpu;
            g.rss += p.rss;
        }
        by.into_values().collect()
    }

    fn top(mut groups: Vec<Group>, n: usize, order: fn(&Group, &Group) -> Ordering) -> Vec<Group> {
        groups.sort_by(order);
        groups.truncate(n);
        groups
    }
}
