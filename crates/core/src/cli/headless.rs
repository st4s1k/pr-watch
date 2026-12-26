#[derive(Clone, Debug, Default)]
pub struct Headless {
    pub prompt: String,
    pub conversation: String,
    pub name: String,
    pub model: String,
    pub effort: String,
    pub include_effort: bool,
    pub settings: String,
    pub add_dir: String,
    pub disallowed_tools: String,
    pub mcp_config: String,
    pub sandbox: bool,
}

impl Headless {
    pub(crate) fn claude_args(&self) -> Vec<String> {
        let pair = |flag: &str, value: &str| {
            if value.is_empty() {
                vec![]
            } else {
                vec![flag.to_string(), value.to_string()]
            }
        };
        let words = |list: &[&str]| {
            list.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
        };
        [
            words(&["-p", &self.prompt]),
            pair("--resume", &self.conversation),
            pair("--name", &self.name),
            pair("--model", &self.model),
            words(&["--permission-mode", "auto"]),
            pair("--effort", &self.effort),
            words(&[
                "--output-format",
                "stream-json",
                "--verbose",
                "--disallowedTools",
                &self.disallowed_tools,
                "--settings",
                &self.settings,
                "--strict-mcp-config",
                "--mcp-config",
                &self.mcp_config,
            ]),
        ]
        .concat()
    }

    pub(crate) fn agy_args(&self) -> Vec<String> {
        let opening = super::Cli::Agy
            .provider()
            .info()
            .opening
            .unwrap_or_default();
        let mut args = vec!["-p".to_string(), opening.to_string()];
        if !self.conversation.is_empty() {
            args.extend(["--conversation".to_string(), self.conversation.clone()]);
        }
        args.extend(
            [
                "--dangerously-skip-permissions",
                "--mode",
                "auto",
                "--disable-slash-commands",
                "--output-format",
                "stream-json",
            ]
            .map(String::from),
        );
        if self.sandbox {
            args.push("--sandbox".to_string());
        }
        if !self.add_dir.is_empty() {
            args.extend(["--add-dir".to_string(), self.add_dir.clone()]);
        }
        if !self.settings.is_empty() {
            args.extend(["--settings".to_string(), self.settings.clone()]);
        }
        args.push("--model".to_string());
        args.push(self.model.clone());
        if self.include_effort && !self.effort.is_empty() {
            args.extend(["--effort".to_string(), self.effort.clone()]);
        }
        args
    }
}
