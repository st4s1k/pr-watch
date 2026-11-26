use super::LandWorld;
use regex::Regex;
use std::sync::LazyLock;

static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"("version"\s*:\s*")([^"]*)(")"#).expect("a fixed pattern"));
static SEMVER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([0-9]+)\.([0-9]+)\.([0-9]+)$").expect("a fixed pattern"));

pub struct VersionClash;

impl VersionClash {
    pub const PLUGIN: &'static str = "devboard/.claude-plugin/plugin.json";
    pub const SETTLES: usize = 50;

    pub fn version_of(text: &str) -> String {
        VERSION
            .captures(text)
            .map_or(String::new(), |found| found[2].to_string())
    }

    fn with_version(text: &str, version: &str) -> String {
        VERSION
            .replace(text, |found: &regex::Captures| {
                format!("{}{version}{}", &found[1], &found[3])
            })
            .into_owned()
    }

    fn numbers(version: &str) -> Option<[u64; 3]> {
        let found = SEMVER.captures(version)?;
        Some([
            found[1].parse().ok()?,
            found[2].parse().ok()?,
            found[3].parse().ok()?,
        ])
    }

    pub fn bump_of(from: &str, to: &str) -> Option<usize> {
        let (from, to) = (Self::numbers(from)?, Self::numbers(to)?);
        let part = (0..3).find(|part| from[*part] != to[*part])?;
        (to[part] > from[part]).then_some(part)
    }

    pub fn bumped(version: &str, part: usize) -> String {
        let Some(now) = Self::numbers(version) else {
            return String::new();
        };
        let next = [0, 1, 2].map(|at| {
            if at < part {
                now[at]
            } else if at == part {
                now[at] + 1
            } else {
                0
            }
        });
        next.map(|number| number.to_string()).join(".")
    }

    pub fn settle_version(
        base: &str,
        main: &str,
        item: &str,
        merge: &mut dyn FnMut(&str, &str, &str) -> Option<String>,
    ) -> Option<(String, String)> {
        let part = Self::bump_of(&Self::version_of(base), &Self::version_of(item))?;
        Self::numbers(&Self::version_of(main))?;
        let version = Self::bumped(&Self::version_of(main), part);
        let text = merge(
            &Self::with_version(base, &version),
            &Self::with_version(main, &version),
            &Self::with_version(item, &version),
        )?;
        Some((text, version))
    }

    pub fn rebase_settled(w: &mut dyn LandWorld) -> Option<Vec<String>> {
        let mut clash = w.rebase_on_main();
        for settles in 0.. {
            let files = clash?;
            let version_only =
                files.len() == 1 && files[0] == Self::PLUGIN && settles < Self::SETTLES;
            let [base, main, item] = if version_only {
                w.stages(Self::PLUGIN)
            } else {
                Default::default()
            };
            let Some((text, version)) =
                Self::settle_version(&base, &main, &item, &mut |base, main, item| {
                    w.merge(base, main, item)
                })
            else {
                w.give_up();
                return Some(files);
            };
            w.say(&format!("  only the board's version clashed with main: {} bumped to {version}, as the item bumped its own", Self::version_of(&main)));
            clash = w.settle(Self::PLUGIN, &text);
        }
        None
    }
}
