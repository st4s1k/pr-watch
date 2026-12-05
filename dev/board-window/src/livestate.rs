use serde_json::Value;

pub struct LiveState;

impl LiveState {
    pub fn block(hook: &Value, transcript: &str) -> Option<String> {
        if hook["stop_hook_active"].as_bool().unwrap_or(false)
            || hook["continuationActive"].as_bool().unwrap_or(false)
        {
            return None;
        }
        let (last, read) = turn(transcript);
        let last = hook["last_assistant_message"]
            .as_str()
            .map_or(last, String::from);
        if read || !tells_to_press(&last) {
            return None;
        }
        let key = first_key(&last)?;
        Some(format!("live-state: you tell the maintainer what to press on {key} and read no live state this turn. Read its folder, GitHub or the app first."))
    }
}

fn tells_to_press(text: &str) -> bool {
    let low = text.to_lowercase();
    low.split(|c: char| !c.is_alphanumeric())
        .any(|w| ["press", "click", "tap"].contains(&w))
}

fn first_key(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).find_map(|i| pr_at(&chars, i).or_else(|| ticket_at(&chars, i)))
}

fn pr_at(c: &[char], i: usize) -> Option<String> {
    if c[i] != '#' || !c.get(i + 1)?.is_ascii_digit() {
        return None;
    }
    let digits: String = c[i + 1..]
        .iter()
        .take_while(|d| d.is_ascii_digit())
        .collect();
    let mut start = i;
    if start > 0 && c[start - 1] == ' ' {
        start -= 1;
    }
    let end = start;
    while start > 0 && (c[start - 1].is_alphanumeric() || c[start - 1] == '-') {
        start -= 1;
    }
    (start < end).then(|| format!("{} #{digits}", c[start..end].iter().collect::<String>()))
}

fn ticket_at(c: &[char], i: usize) -> Option<String> {
    if i > 0 && (c[i - 1].is_alphanumeric() || c[i - 1] == '-') {
        return None;
    }
    let letters = c[i..].iter().take_while(|d| d.is_ascii_uppercase()).count();
    if letters < 2 || c.get(i + letters) != Some(&'-') {
        return None;
    }
    let digits: String = c[i + letters + 1..]
        .iter()
        .take_while(|d| d.is_ascii_digit())
        .collect();
    (!digits.is_empty())
        .then(|| format!("{}-{digits}", c[i..i + letters].iter().collect::<String>()))
}

fn reads_live_state(cmd: &str) -> bool {
    cmd.contains(".pr-watch/checkouts/")
        || cmd.contains("gh pr view")
        || cmd.contains("gh pr checks")
        || cmd
            .split([';', '&', '|', '\n'])
            .any(|p| p.trim_start().starts_with("prw ") || p.trim_start().starts_with("prw-dev "))
        || (cmd.contains("sqlite3") && cmd.contains(".pr-watch/pr-watch.db"))
}

fn turn(transcript: &str) -> (String, bool) {
    let (mut last, mut read) = (String::new(), false);
    for line in transcript
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let blocks = line["message"]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        match line["type"].as_str() {
            Some("user") if !blocks.iter().any(|b| b["type"] == "tool_result") => {
                (last, read) = (String::new(), false);
            }
            Some("USER_INPUT") => {
                (last, read) = (String::new(), false);
            }
            Some("assistant") => {
                for b in &blocks {
                    if b["type"] == "tool_use"
                        && b["name"] == "Bash"
                        && reads_live_state(b["input"]["command"].as_str().unwrap_or(""))
                    {
                        read = true;
                    }
                    if b["type"] == "text" {
                        last = b["text"].as_str().unwrap_or("").to_string();
                    }
                }
            }
            Some("PLANNER_RESPONSE") => {
                for tc in line["tool_calls"].as_array().into_iter().flatten() {
                    if tc["name"] == "run_command"
                        && reads_live_state(tc["args"]["CommandLine"].as_str().unwrap_or(""))
                    {
                        read = true;
                    }
                }
                if let Some(c) = line["content"].as_str().filter(|s| !s.is_empty()) {
                    last = c.to_string();
                }
            }
            _ => {}
        }
    }
    (last, read)
}
