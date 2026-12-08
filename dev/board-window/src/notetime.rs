use crate::guard::segments;
use jiff::civil::{Date, DateTime};
use regex::Regex;
use serde_json::Value;

const ADVICE: &str = "write the line with Bash and take its time from `date` in the same command: t=$(date '+%H:%M'), then \"- $t ...\" in an unquoted heredoc.";
const TOPICS: &str = ".pr-watch-dev/topics/";

pub(crate) fn refusal(tool: &str, input: &Value, now: DateTime) -> Option<String> {
    ahead_in_topic(tool, input, now)
        .or_else(|| later(tool, input, now))
        .or_else(|| typed(tool, input))
}

fn typed(tool: &str, input: &Value) -> Option<String> {
    if !matches!(tool, "Bash" | "run_command") {
        return None;
    }
    let cmd = input
        .get("command")
        .or_else(|| input.get("CommandLine"))
        .and_then(Value::as_str)?;
    let (shell, heredocs) = split_heredocs(cmd);
    let topics = Topics::of(&shell);
    heredocs
        .iter()
        .filter(|(opener, _)| segments(opener).iter().any(|w| topics.appended(w)))
        .find_map(|(_, body)| leading_time(body))
        .or_else(|| {
            segments(&shell)
                .iter()
                .find_map(|words| written_by_words(words, &topics))
        })
        .map(|time| format!("topic-time: {time} is typed by hand: {ADVICE}"))
}

fn split_heredocs(cmd: &str) -> (String, Vec<(&str, String)>) {
    let open = lazy_regex::regex!(r#"(?:^|[^<])<<-?\s*\\?["']?(\w+)"#);
    let (mut shell, mut heredocs) = (String::new(), Vec::new());
    let mut lines = cmd.lines();
    while let Some(line) = lines.next() {
        shell.push_str(line);
        shell.push('\n');
        if let Some(end) = open.captures(line).and_then(|c| c.get(1)) {
            let body: Vec<&str> = lines
                .by_ref()
                .take_while(|l| l.trim() != end.as_str())
                .collect();
            heredocs.push((line, body.join("\n")));
        }
    }
    (shell, heredocs)
}

struct Topics(Vec<String>);

impl Topics {
    fn of(shell: &str) -> Self {
        let names = segments(shell)
            .iter()
            .flatten()
            .filter_map(|w| w.split_once('='))
            .filter(|(_, value)| value.contains(TOPICS))
            .flat_map(|(name, _)| [format!("${name}"), format!("${{{name}}}")])
            .collect();
        Self(names)
    }

    fn is(&self, path: &str) -> bool {
        path.contains(TOPICS) || self.0.iter().any(|v| v == path)
    }

    fn appended(&self, words: &[String]) -> bool {
        let redirected = words.iter().enumerate().any(|(i, word)| {
            word.split_once(">>").is_some_and(|(_, rest)| {
                let target = if rest.is_empty() {
                    words.get(i + 1).map_or("", String::as_str)
                } else {
                    rest
                };
                self.is(target)
            })
        });
        let teed = words.iter().any(|w| w == "tee")
            && words.iter().any(|w| w == "-a" || w == "--append")
            && words.iter().any(|w| self.is(w));
        redirected || teed
    }
}

fn written_by_words(words: &[String], topics: &Topics) -> Option<String> {
    let at = words.iter().position(|w| !w.contains('='))?;
    let args = &words[at + 1..];
    match words[at].as_str() {
        "echo" | "printf" if topics.appended(args) => args
            .iter()
            .find_map(|a| leading_time(&a.replace("\\n", "\n")))
            .or_else(|| leading_time(&args.join(" "))),
        "sed" if args.iter().any(|a| a.starts_with("-i")) && args.iter().any(|a| topics.is(a)) => {
            args.iter().find_map(|a| inserted_time(a))
        }
        _ => None,
    }
}

fn leading_time(text: &str) -> Option<String> {
    let head = lazy_regex::regex!(r"(?m)^- ((?:\d{4}-\d{2}-\d{2} )?\d{2}:\d{2})(?:[.,:\s]|$)");
    Some(head.captures(text)?[1].to_string())
}

fn inserted_time(script: &str) -> Option<String> {
    let insert = lazy_regex::regex!(
        r"(?:^|[\d$/;{ ])[aic](?:\\\n|[\\ ])?[ \t]*(- (?:\d{4}-\d{2}-\d{2} )?\d{2}:\d{2}[^\n]*)"
    );
    leading_time(script).or_else(|| leading_time(&insert.captures(script)?[1]))
}

const SLACK_MINUTES: i32 = 5;
const SLACK: jiff::SignedDuration = jiff::SignedDuration::from_mins(SLACK_MINUTES as i64);

fn heads() -> [&'static Regex; 4] {
    [
        lazy_regex::regex!(
            r"^- (?P<h>\d{2}):(?P<m>\d{2})(?: \((?P<d>\d{4}-\d{2}-\d{2})\))?(?:[.,\s]|$)"
        ),
        lazy_regex::regex!(r"^##.*\((?P<d>\d{4}-\d{2}-\d{2}) (?P<h>\d{2}):(?P<m>\d{2})\)"),
        lazy_regex::regex!(r"Opened: (?P<d>\d{4}-\d{2}-\d{2}) (?P<h>\d{2}):(?P<m>\d{2})"),
        lazy_regex::regex!(
            r"^(?:- )?\w[^()>]{0,60}?\((?P<d>\d{4}-\d{2}-\d{2}) (?P<h>\d{2}):(?P<m>\d{2})\)"
        ),
    ]
}

fn written<'a>(tool: &str, input: &'a Value) -> Option<(&'a str, Vec<&'a str>)> {
    let text = |k: &str| input.get(k).and_then(Value::as_str);
    match tool {
        "Bash" | "run_command" => {
            let cmd = text("command").or_else(|| text("CommandLine"))?;
            Some((cmd, vec![cmd]))
        }
        "Write" | "write_file" => Some((
            text("file_path").or_else(|| text("Path"))?,
            vec![text("content").or_else(|| text("Content"))?],
        )),
        "Edit" | "edit_file" => {
            let path = text("file_path").or_else(|| text("Path"))?;
            let mut list: Vec<&str> = text("new_string")
                .or_else(|| text("Replacement"))
                .into_iter()
                .collect();
            if let Some(edits) = input.get("Edits").and_then(Value::as_array) {
                list.extend(
                    edits
                        .iter()
                        .filter_map(|e| e.get("Replacement").and_then(Value::as_str)),
                );
            }
            if list.is_empty() {
                return None;
            }
            Some((path, list))
        }
        _ => None,
    }
}

fn unquoted(bodies: Vec<&str>) -> impl Iterator<Item = &str> {
    bodies
        .into_iter()
        .flat_map(str::lines)
        .filter(|l| !l.trim_start().starts_with('>'))
}

fn ahead_in_topic(tool: &str, input: &Value, now: DateTime) -> Option<String> {
    if matches!(tool, "Bash" | "run_command") {
        return None;
    }
    let (_, bodies) = written(tool, input).filter(|(path, _)| path.contains(TOPICS))?;
    let stamp = lazy_regex::regex!(r"\b(\d{4}-\d{2}-\d{2}) (\d{2}):(\d{2})\b");
    let (today, clock) = (now.date(), (now.hour(), now.minute()));
    unquoted(bodies)
        .flat_map(|line| stamp.captures_iter(line))
        .find_map(|c| {
            let date: Date = c[1].parse().ok()?;
            let (h, m): (i8, i8) = (c[2].parse().ok()?, c[3].parse().ok()?);
            (date == today && (h, m) > clock).then(|| {
                format!(
                    "topic-time: {date} {h:02}:{m:02} is later than now ({:02}:{:02}): run `date` first, then {ADVICE}",
                    clock.0, clock.1
                )
            })
        })
}

fn later(tool: &str, input: &Value, now: DateTime) -> Option<String> {
    let (target, bodies) = written(tool, input)?;
    if !["dev/topics/", "dev/memory/", TOPICS]
        .iter()
        .any(|d| target.contains(d))
    {
        return None;
    }
    unquoted(bodies).find_map(|line| later_than(line, now))
}

fn later_than(line: &str, now: DateTime) -> Option<String> {
    let (hour, minute) = (now.hour(), now.minute());
    heads().iter().find_map(|re| {
        let c = re.captures(line)?;
        let (h, m) = (c["h"].parse::<i8>().ok()?, c["m"].parse::<i8>().ok()?);
        let date = c.name("d").and_then(|d| d.as_str().parse::<Date>().ok());
        let ahead = match date {
            Some(d) => d.at(h, m, 0, 0) > now.date().at(hour, minute, 0, 0) + SLACK,
            None => (SLACK_MINUTES + 1..=720).contains(
                &(i32::from(h) * 60 + i32::from(m) - i32::from(hour) * 60 - i32::from(minute)),
            ),
        };
        let time = match date {
            Some(d) => format!("{d} {h:02}:{m:02}"),
            None => format!("{h:02}:{m:02}"),
        };
        ahead.then(|| format!("{time} is later than now ({hour:02}:{minute:02}): {ADVICE}"))
    })
}
