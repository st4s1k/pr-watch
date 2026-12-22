use crate::program::Program;
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

pub const DEV_FILTER: &str = concat!(
    "(package(=prw-app) & (binary(=pr-watch-app) | test(/^devchat::/))) | ",
    "(package(=prw-window) & (",
    "test(/^(devchat|devpanes|profile|uikit|windowhosts|usageline|devchatbutton::developer)::/) | ",
    "test(/^icon::dev_/) | ",
    "test(/^iconbar::build_notifications_uses_bell_icon$/) | ",
    "test(/^look::ui_kit_picture$/) | ",
    "test(/^frame::(a_developer_build_lists_the_ui_kit_in_the_view_menu|keys_show_the_nth_pane_and_the_next_one|ctrl_tab_steps_through_the_tools_of_a_slot_and_wraps)$/) | ",
    "test(/^tray::.*the_status_item_is_made_with_the_fixed_autosave_name$/))) | ",
    "not (package(=prw-app) | package(=prw-window))"
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packages {
    pub guard: String,
    pub dev: Vec<String>,
    pub crates: Vec<(String, String)>,
}

impl Default for Packages {
    fn default() -> Self {
        Packages {
            guard: "ticket-workflow".to_string(),
            dev: vec!["prw-app".to_string(), "prw-window".to_string()],
            crates: vec![],
        }
    }
}

impl Packages {
    pub fn of(metadata: &str) -> Option<Packages> {
        let json: Value = serde_json::from_str(metadata).ok()?;
        let packages = json["packages"].as_array()?;
        let named = |package: &Value| package["name"].as_str().map(str::to_string);
        let guard = packages
            .iter()
            .find(|p| {
                p["targets"]
                    .as_array()
                    .is_some_and(|targets| targets.iter().any(|t| t["name"] == "testsuite"))
            })
            .and_then(named)?;
        let dev: Vec<String> = packages
            .iter()
            .filter(|p| {
                p["features"]["dev"]
                    .as_array()
                    .is_some_and(|uses| uses.iter().any(|u| u == "dep:prw-dev"))
            })
            .filter_map(named)
            .collect();
        if dev.is_empty() {
            return None;
        }
        let root = Path::new(json["workspace_root"].as_str().unwrap_or(""));
        let crates = packages
            .iter()
            .filter_map(|p| {
                let manifest = Path::new(p["manifest_path"].as_str()?);
                let dir = manifest.parent()?.strip_prefix(root).ok()?;
                Some((dir.to_str()?.to_string(), named(p)?))
            })
            .collect();
        Some(Packages { guard, dev, crates })
    }

    pub fn read(folder: &Path) -> Packages {
        Command::new(Program::cargo_of_env())
            .args(["metadata", "--no-deps", "--format-version=1", "--offline"])
            .current_dir(folder)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|ran| ran.status.success())
            .and_then(|ran| Self::of(&String::from_utf8_lossy(&ran.stdout)))
            .unwrap_or_default()
    }

    pub fn dev_clippy(&self) -> Vec<String> {
        let mut args = vec!["clippy".to_string()];
        for name in &self.dev {
            args.extend(["-p".to_string(), name.clone()]);
        }
        args.extend(
            [
                "--all-targets",
                "--features",
                "dev",
                "--message-format=json",
            ]
            .map(String::from),
        );
        args
    }

    pub fn dev_test(&self) -> Vec<String> {
        let mut args: Vec<String> = ["nextest", "run", "--no-fail-fast"]
            .map(String::from)
            .to_vec();
        for name in self.dev.iter().filter(|n| n.as_str() != self.guard) {
            args.extend(["-p".to_string(), name.clone()]);
        }
        args.extend([
            "--features".to_string(),
            "dev".to_string(),
            "-E".to_string(),
            DEV_FILTER.to_string(),
        ]);
        args
    }

    pub fn guard_test(&self, filter: &str) -> Vec<String> {
        [
            "nextest",
            "run",
            "--no-fail-fast",
            "-p",
            &self.guard,
            "-E",
            filter,
        ]
        .map(String::from)
        .to_vec()
    }

    pub fn app_test(&self, touched: &[String]) -> Vec<String> {
        let mut args: Vec<String> = ["nextest", "run", "--no-fail-fast"]
            .map(String::from)
            .to_vec();
        let mut filter = format!(
            "not ((package(={}) & test(/^code::/)) | (package(=prw-ui) & binary(=all) & test(/^rules::/)))",
            self.guard
        );
        if let Some(reached) = self.reached(touched) {
            args.push("--no-tests=pass".to_string());
            filter = format!("({reached}) & {filter}");
        }
        args.extend(["-E".to_string(), filter]);
        args
    }

    fn reached(&self, touched: &[String]) -> Option<String> {
        let names: Option<Vec<String>> = touched
            .iter()
            .map(|dir| {
                self.crates
                    .iter()
                    .find(|known| &known.0 == dir)
                    .map(|known| format!("rdeps(={})", known.1))
            })
            .collect();
        names
            .filter(|names| !names.is_empty())
            .map(|names| names.join(" | "))
    }
}
