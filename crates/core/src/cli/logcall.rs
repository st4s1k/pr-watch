use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct LogCall {
    pub id: String,
    pub name: String,
    pub input: Value,
    pub background: bool,
}

impl LogCall {
    pub fn kind(&self) -> String {
        let own = match self.name.as_str() {
            "Read" | "read_file" | "view_file" | "list_dir" => "read",
            "Edit"
            | "MultiEdit"
            | "edit_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "sed_file" => "edit",
            "Write" | "write_file" | "write_to_file" => "write",
            "Bash" | "run_command" => "run",
            "Grep" | "grep_search" => "search",
            "Glob" | "find_by_name" => "find",
            "Agent" | "Task" | "invoke_subagent" => "agent",
            "TodoWrite" => "plan",
            "WebFetch" | "search_web" => "fetch",
            _ => return self.name.to_lowercase().chars().take(7).collect(),
        };
        own.to_string()
    }

    pub fn shell_command(&self) -> Option<&str> {
        const KEYS: [(&str, &str); 2] = [("Bash", "command"), ("run_command", "CommandLine")];
        KEYS.iter()
            .find(|(tool, _)| *tool == self.name)
            .and_then(|(_, key)| self.input[*key].as_str())
    }

    pub fn shell_description(&self) -> Option<&str> {
        ["description", "toolSummary"]
            .into_iter()
            .find_map(|key| self.input[key].as_str().filter(|s| !s.is_empty()))
    }

    pub fn is_file_tool(&self) -> bool {
        matches!(
            self.name.as_str(),
            "Read"
                | "Write"
                | "Edit"
                | "MultiEdit"
                | "NotebookEdit"
                | "read_file"
                | "view_file"
                | "write_file"
                | "write_to_file"
                | "edit_file"
                | "replace_file_content"
                | "multi_replace_file_content"
                | "sed_file"
        )
    }

    pub fn file_path(&self) -> Option<&Value> {
        [
            "file_path",
            "notebook_path",
            "Path",
            "AbsolutePath",
            "TargetFile",
            "File",
        ]
        .into_iter()
        .find_map(|key| (!self.input[key].is_null()).then_some(&self.input[key]))
    }

    pub fn is_edit_diff(&self) -> bool {
        matches!(self.name.as_str(), "Edit" | "edit_file")
    }

    pub fn old_text(&self) -> Option<&Value> {
        ["old_string", "Target"]
            .into_iter()
            .find_map(|key| (!self.input[key].is_null()).then_some(&self.input[key]))
    }

    pub fn new_text(&self) -> Option<&Value> {
        ["new_string", "Replacement"]
            .into_iter()
            .find_map(|key| (!self.input[key].is_null()).then_some(&self.input[key]))
    }

    pub fn is_write(&self) -> bool {
        matches!(self.name.as_str(), "Write" | "write_file" | "write_to_file")
    }

    pub fn write_content(&self) -> Option<&Value> {
        ["content", "Content", "CodeContent"]
            .into_iter()
            .find_map(|key| (!self.input[key].is_null()).then_some(&self.input[key]))
    }

    pub fn summary_value(&self) -> Option<&Value> {
        [
            "pattern",
            "description",
            "url",
            "query",
            "Pattern",
            "Query",
            "Url",
        ]
        .into_iter()
        .map(|key| &self.input[key])
        .find(|v| match v {
            Value::Null | Value::Bool(false) => false,
            Value::String(s) => !s.is_empty(),
            Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
            _ => true,
        })
    }
}
