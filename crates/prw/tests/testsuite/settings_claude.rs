//! Settings › Jira and Settings › Claude Code (part 6 of the first run, Settings and install), end to end: `prw` runs as
//! a program in the sandbox with the fake gh, the fake Jira, a fake `claude` and a release folder of three small skills.
//! Jira: Test asks who the token belongs to, Save keeps the pair where `prw jira login` keeps it, and Jira connected
//! shows the rows that waited for it. Claude Code: each switch does what its `prw install` flag does and off undoes it,
//! "How it works" reads the installed copy else the release's, and the rules and instructions act at once.
use crate::common;

use std::fs;
use std::path::PathBuf;

use common::pages::{is_open, names};
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

const SKILL: &str = "---\nname: prw-ticket-workflow\n---\n# prw-ticket-workflow\nHow a ticket gets delivered.\n\n\
## 1. Read the ticket\nRead the ticket and its parent first.\n\n## 2. Plan\nWrite the plan.\n\n## Rules\nKeep it small.\n";
const README: &str = "# Ticket board\n\n## 1. Open the pane\nThe pane lists your stories.\n";

struct World {
    s: Sandbox,
    server: Server,
}

impl World {
    fn new(config: &str) -> World {
        World::with(config, &[])
    }

    /// A world whose `prw serve` has `env` besides the release folder.
    fn with(config: &str, env: &[(&str, &str)]) -> World {
        let s = Sandbox::new(PRW);
        s.config(config);
        s.install("fake-tty", "claude");
        let release = s.root().join("release");
        for name in [
            "prw-pr-review",
            "prw-pr-fix",
            "prw-write-ticket",
            "prw-ticket-workflow",
        ] {
            let folder = release.join("skills").join(name);
            fs::create_dir_all(&folder).unwrap();
            let text = if name == "prw-ticket-workflow" {
                SKILL.to_string()
            } else {
                format!("# {name} of the release\n")
            };
            fs::write(folder.join("SKILL.md"), text).unwrap();
        }
        fs::write(
            release.join("skills/prw-ticket-workflow/TEAM.example.md"),
            "the team\n",
        )
        .unwrap();
        let board = release.join("plugins/ticketboard/ticketboard");
        fs::create_dir_all(&board).unwrap();
        fs::write(board.join("README.md"), README).unwrap();
        let place = release.to_string_lossy().into_owned();
        let open_log = s.root().join("open.log").to_string_lossy().into_owned();
        let mut all = vec![
            ("PRW_RELEASE_DIR", place.as_str()),
            ("PRW_OPEN_LOG", open_log.as_str()),
        ];
        all.extend_from_slice(env);
        let server = Server::start(&s, &all);
        World { s, server }
    }

    fn page(&self, path: &str) -> String {
        let reply = self.server.page(path);
        assert_eq!(reply.code, 200, "{path}: {}", reply.body);
        plain(&reply.body)
    }

    fn post(&self, path: &str, fields: &[(&str, &str)]) -> String {
        let reply = self.server.form(path, fields);
        assert_eq!(reply.code, 200, "{path}: {}", reply.body);
        plain(&reply.body)
    }

    /// One Claude Code switch pressed: the section again, with what happened.
    fn switch(&self, which: &str, on: bool) -> String {
        let mut fields = vec![("which", which)];
        if on {
            fields.push(("on", "1"));
        }
        self.post("/settings/claude/switch", &fields)
    }

    fn claude(&self, file: &str) -> PathBuf {
        self.s.home().join(".claude").join(file)
    }

    fn settings(&self) -> Value {
        let text = fs::read_to_string(self.claude("settings.json")).unwrap_or("{}".into());
        serde_json::from_str(&text).unwrap()
    }

    fn config(&self) -> String {
        fs::read_to_string(self.s.state().join("config.json")).unwrap()
    }

    /// Every call to the system's opener, as `what path`.
    fn opened(&self) -> Vec<String> {
        let text = fs::read_to_string(self.s.root().join("open.log")).unwrap_or_default();
        text.lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .map(|call| {
                format!(
                    "{} {}",
                    call["what"].as_str().unwrap(),
                    call["path"].as_str().unwrap()
                )
            })
            .collect()
    }

    fn credentials(&self) -> PathBuf {
        self.s.home().join(".config/jira/credentials")
    }
}

/// The page's text as a reader sees it: the slash and the apostrophe the templates escape.
fn plain(html: &str) -> String {
    html.replace("&#x2f;", "/").replace("&#x27;", "'")
}

/// Whether the switch of `which` shows on in the section's page.
fn on(html: &str, which: &str) -> bool {
    let mark = format!("data-extra=\"{which}\" data-on=\"");
    let after = html
        .split(&mark)
        .nth(1)
        .unwrap_or_else(|| panic!("no switch {which}"));
    after.starts_with('1')
}

/// The part of the section's page that is the switch row of `which`.
fn row_of<'a>(html: &'a str, which: &str) -> &'a str {
    let from = html.find(&format!("data-extra=\"{which}\"")).unwrap();
    let rest = &html[from + 1..];
    &html[from..from + 1 + rest.find("data-extra=").unwrap_or(rest.len())]
}

#[test]
fn settings_jira_and_claude_code_do_what_their_install_flags_do() {
    jira_is_tested_saved_and_connects_the_rows_that_waited_for_it();
    each_claude_code_switch_does_its_install_flag_and_off_undoes_it();
    the_ticket_skill_row_is_prws_and_never_touches_your_own_folder();
    how_it_works_reads_your_copy_else_the_release();
    the_rules_and_your_instructions_act_at_once();
    the_phone_may_look_but_not_change();
}

#[test]
fn a_switch_that_fails_says_why_under_it_and_keeps_nothing() {
    let w = World::new("{}");
    fs::create_dir_all(w.claude("")).unwrap();
    fs::write(w.claude("settings.json"), r#"{"hooks": 3}"#).unwrap();
    let why = "not shaped as Claude Code's settings";

    // A switch sends only its own state. htmx adds the page's form to its press: a box with a name would send
    // another switch's "on" with it, and no switch could be turned off while another is on.
    let html = w.page("/settings/claude");
    assert!(!html.contains(r#"name="on""#), "{html}");
    let sends = r#"hx-vals='{"which": "waiting_prs", "on": "1"}'"#;
    assert!(row_of(&html, "waiting_prs").contains(sends), "{html}");

    let html = w.switch("waiting_prs", true);
    assert!(!on(&html, "waiting_prs"), "the switch stays off");
    let row = row_of(&html, "waiting_prs");
    let said = row
        .split(r#"<div class="err" id="e-tools_waiting_prs">"#)
        .nth(1)
        .unwrap_or_else(|| panic!("no red line in the row: {row}"));
    let said = said.split("</div>").next().unwrap();
    assert!(said.contains(why), "{said}");
    assert_eq!(html.matches(why).count(), 1, "said once: {html}");
    assert!(!html.contains(r#"class="note""#), "{html}");
    let kept: Value = serde_json::from_str(&w.config()).unwrap();
    assert_ne!(kept["session_list"], json!(true), "{kept}");
    assert_eq!(w.settings(), json!({"hooks": 3}), "Claude's file as it was");
    // The form's check as you type knows nothing of a switch: its answer leaves the red line alone.
    let check = w.post("/settings/claude/check", &[]);
    assert!(!check.contains("e-tools_waiting_prs"), "{check}");
}

fn jira_is_tested_saved_and_connects_the_rows_that_waited_for_it() {
    let jira = FakeJira::start(&[(
        "GET /rest/api/3/myself",
        r#"{"displayName": "Octo Reviewer"}"#,
    )]);
    let refusing = FakeJira::start(&[(
        "GET /rest/api/3/myself",
        r#"401 {"errorMessages": ["Unauthorized"]}"#,
    )]);
    let w = World::new(&json!({"jira_site": jira.url}).to_string());

    let html = w.page("/settings/jira");
    let (outside, inside) = names(&html);
    assert_eq!(outside, ["Site", "Work email", "API token", "Jira team"]);
    assert!(inside.is_empty(), "{inside:?}");
    assert!(names(&w.page("/settings/tickets"))
        .1
        .contains(&"Tickets folder".into()));
    assert!(html.contains("Create a token"), "{html}");
    assert!(html.contains(r#"type="password""#), "{html}");
    assert!(html.contains("jira-test"), "the Test button");
    assert!(!html.contains("saved (leave empty to keep)"));
    // Until the login is saved, the rows that need Jira are one line with a Jira button.
    assert!(!names(&w.page("/settings/automation"))
        .0
        .contains(&"Plan by itself".into()));
    assert!(w
        .page("/settings/tickets")
        .contains(r#"class="field jira-line""#));

    // Test asks Jira who the token belongs to and saves nothing.
    let said = w.post(
        "/settings/jira/test",
        &[
            ("jira_site", &jira.url),
            ("jira_email", "octo@work.test"),
            ("jira_token", "tok-1"),
        ],
    );
    assert!(said.contains("Connected as Octo Reviewer"), "{said}");
    assert!(!w.credentials().exists());
    assert_eq!(jira.seen().len(), 1, "one question to Jira, nothing else");
    // A personal address Jira refuses: the page says to use the work email.
    let said = w.post(
        "/settings/jira/test",
        &[
            ("jira_site", &refusing.url),
            ("jira_email", "me@mail.test"),
            ("jira_token", "tok-1"),
        ],
    );
    assert!(
        said.contains(
            "HTTP 401: Jira refused this email and token. Use your work email. A personal address fails even with a good token."
        ),
        "{said}"
    );
    // A site left empty is the saved one.
    let said = w.post(
        "/settings/jira/test",
        &[
            ("jira_site", ""),
            ("jira_email", "a@b.test"),
            ("jira_token", "x"),
        ],
    );
    assert!(said.contains("Connected as Octo Reviewer"), "{said}");
    let said = w.post(
        "/settings/jira/test",
        &[
            ("jira_site", &jira.url),
            ("jira_email", ""),
            ("jira_token", ""),
        ],
    );
    assert!(
        said.contains("Write your work email and paste the token"),
        "{said}"
    );

    // Save keeps the pair where `prw jira login` keeps it, readable only by you, and never in config.json.
    let said = w.post(
        "/settings/jira/login",
        &[("jira_email", "octo@work.test"), ("jira_token", "tok-1")],
    );
    assert!(said.contains("Saved"), "{said}");
    let file = fs::read_to_string(w.credentials()).unwrap();
    assert_eq!(file, "JIRA_EMAIL=octo@work.test\nJIRA_TOKEN=tok-1\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(w.credentials()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert!(!w.config().contains("tok-1") && !w.config().contains("octo@work.test"));
    // An empty token keeps the saved one; an empty email is refused and changes nothing.
    w.post(
        "/settings/jira/login",
        &[("jira_email", "octo@other.test"), ("jira_token", "")],
    );
    assert_eq!(
        fs::read_to_string(w.credentials()).unwrap(),
        "JIRA_EMAIL=octo@other.test\nJIRA_TOKEN=tok-1\n"
    );
    let said = w.post(
        "/settings/jira/login",
        &[("jira_email", ""), ("jira_token", "tok-2")],
    );
    assert!(said.contains("Write your work email"), "{said}");
    assert_eq!(
        fs::read_to_string(w.credentials())
            .unwrap()
            .matches("tok-1")
            .count(),
        1
    );

    // The page shows the saved pair without the token, and Jira is connected: the rows that waited show.
    let html = w.page("/settings/jira");
    assert!(html.contains("octo@other.test"), "{html}");
    assert!(html.contains("saved (leave empty to keep)"), "{html}");
    assert!(!html.contains("tok-1"));
    assert!(names(&w.page("/settings/automation"))
        .0
        .contains(&"Plan by itself".into()));
    let tickets = w.page("/settings/tickets");
    assert!(!tickets.contains(r#"class="field jira-line""#));
    assert!(names(&tickets).0.contains(&"Jira moves".into()));
}

fn each_claude_code_switch_does_its_install_flag_and_off_undoes_it() {
    let w = World::new("{}");
    fs::create_dir_all(w.claude("")).unwrap();
    fs::write(w.claude("settings.json"), r#"{"model": "x"}"#).unwrap();
    let skill_dir = w.claude("skills");
    let link = |name: &str| skill_dir.join(name);

    let html = w.page("/settings/claude");
    let (outside, inside) = names(&html);
    assert_eq!(
        outside,
        [
            "Review skills",
            "Show waiting PRs when you start Claude",
            "Ticket-workflow skill",
            "Ticket board"
        ]
    );
    assert_eq!(inside, ["Your instructions", "Permission rules"]);
    assert!(!is_open(&html), "the fold is closed at first");
    assert!(html.contains("How it works"), "{html}");
    for which in [
        "review_skills",
        "waiting_prs",
        "ticket_workflow",
        "ticket_board",
    ] {
        assert!(!on(&html, which), "{which} is off at first");
    }
    assert!(
        html.contains("data:image/png;base64,"),
        "the board's picture"
    );
    assert!(
        html.contains(r#"<option value="prw-pr-review" selected>"#),
        "How it works opens on the review skill"
    );

    // Review skills: --skills. A folder of your own at a plain name is never touched.
    fs::create_dir_all(link("write-ticket")).unwrap();
    fs::write(link("write-ticket").join("SKILL.md"), "mine\n").unwrap();
    let html = w.switch("review_skills", true);
    assert!(on(&html, "review_skills"));
    assert!(link("prw-write-ticket").is_symlink(), "linked to its copy");
    assert_eq!(
        fs::read_to_string(link("write-ticket").join("SKILL.md")).unwrap(),
        "mine\n"
    );
    assert!(
        !link("prw-ticket-workflow").exists(),
        "an optional skill waits for its own switch"
    );
    assert!(w
        .s
        .state()
        .join("skills/prw-write-ticket/SKILL.md")
        .is_file());
    assert!(w
        .s
        .state()
        .join("skills-base/prw-write-ticket/SKILL.md")
        .is_file());
    let again = w.switch("review_skills", true);
    assert!(on(&again, "review_skills"));
    w.switch("review_skills", false);
    assert!(!link("prw-write-ticket").exists(), "off takes the link out");
    assert!(
        link("write-ticket").is_dir() && !link("write-ticket").is_symlink(),
        "your folder is never touched"
    );
    assert!(
        w.s.state()
            .join("skills/prw-write-ticket/SKILL.md")
            .is_file(),
        "the copy and its edits stay"
    );

    // Show waiting PRs: --session-list. The hook goes in after a backup of the file; off takes only it out.
    let html = w.switch("waiting_prs", true);
    assert!(on(&html, "waiting_prs"));
    let settings = w.settings();
    for event in ["SessionStart", "UserPromptSubmit"] {
        let line = settings["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(line.contains("session-start"), "{event}: {line}");
    }
    assert_eq!(settings["model"], "x");
    let backups = fs::read_dir(w.s.state().join("backups")).unwrap().count();
    assert_eq!(backups, 1);
    assert!(
        w.config().contains("\"session_list\": true"),
        "{}",
        w.config()
    );
    w.switch("waiting_prs", true);
    assert_eq!(
        fs::read_dir(w.s.state().join("backups")).unwrap().count(),
        1,
        "a second press changes nothing"
    );
    let html = w.switch("waiting_prs", false);
    assert!(!on(&html, "waiting_prs"));
    assert!(w.settings().get("hooks").is_none());
    assert_eq!(w.settings()["model"], "x");
    assert!(w.config().contains("\"session_list\": false"));

    // Ticket-workflow skill: --ticket-workflow installs PR Watch's prw-ticket-workflow.
    let html = w.switch("ticket_workflow", true);
    assert!(on(&html, "ticket_workflow"));
    assert!(link("prw-ticket-workflow").is_symlink());
    assert!(w
        .s
        .state()
        .join("skills/prw-ticket-workflow/TEAM.example.md")
        .is_file());
    let html = w.switch("ticket_workflow", false);
    assert!(!on(&html, "ticket_workflow"));
    assert!(!link("prw-ticket-workflow").exists());

    // Ticket board: --ticket-board. It turns the skill on too; off removes the plugin and leaves the skill.
    let html = w.switch("ticket_board", true);
    assert!(
        on(&html, "ticket_board") && on(&html, "ticket_workflow"),
        "{html}"
    );
    let plugins = fs::read_to_string(w.claude("plugins/installed_plugins.json")).unwrap();
    assert!(plugins.contains("ticketboard@pr-watch"), "{plugins}");
    assert!(link("prw-ticket-workflow").is_symlink());
    let html = w.switch("ticket_board", false);
    assert!(!on(&html, "ticket_board") && on(&html, "ticket_workflow"));
    assert!(
        !fs::read_to_string(w.claude("plugins/installed_plugins.json"))
            .unwrap()
            .contains("ticketboard")
    );
    // Turning the skill off with the board on turns the board off too.
    w.switch("ticket_board", true);
    let html = w.switch("ticket_workflow", false);
    assert!(
        !on(&html, "ticket_board") && !on(&html, "ticket_workflow"),
        "{html}"
    );

    // A developer's linked copy of the board shows "Linked from your copy" and is never touched.
    #[cfg(unix)]
    {
        let live = w.s.root().join("live-board");
        fs::create_dir_all(&live).unwrap();
        std::os::unix::fs::symlink(&live, link("ticketboard")).unwrap();
        let html = w.page("/settings/claude");
        assert!(
            on(&html, "ticket_board") && html.contains("Linked from your copy"),
            "{html}"
        );
        w.switch("ticket_board", false);
        assert!(link("ticketboard").is_symlink(), "a linked copy stays");
    }
    assert_eq!(w.server.page("/settings/claude/nowhere").code, 404);
    assert_eq!(
        w.server
            .form(
                "/settings/claude/switch",
                &[("which", "nothing"), ("on", "1")]
            )
            .code,
        400
    );
}

/// Every file under `dir` with its bytes: what "byte for byte the same" compares.
fn bytes_under(dir: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(bytes_under(&entry.path()));
        } else {
            found.push((entry.path(), fs::read(entry.path()).unwrap()));
        }
    }
    found.sort();
    found
}

fn the_ticket_skill_row_is_prws_and_never_touches_your_own_folder() {
    let w = World::new("{}");
    let skills = w.claude("skills");
    // Your own ticket-workflow: a real folder with the team's rules, a nested file and a file the release lacks.
    let mine = skills.join("ticket-workflow");
    fs::create_dir_all(mine.join("nested")).unwrap();
    fs::write(mine.join("SKILL.md"), "mine: load prw-ticket-workflow\n").unwrap();
    fs::write(mine.join("TEAM.md"), "the team's rules\n").unwrap();
    fs::write(mine.join("nested/DEV-ENVIRONMENT.md"), [0u8, 159, 146, 150]).unwrap();
    let before = bytes_under(&mine);

    // Your own folder alone is not PR Watch's skill: the row says not installed, and the words name your skill.
    let html = w.page("/settings/claude");
    assert!(!on(&html, "ticket_workflow"), "{html}");
    assert!(row_of(&html, "ticket_workflow").contains("Not installed."));
    assert!(
        html.contains("<summary>How it works</summary>"),
        "one arrow, the caret: {html}"
    );

    // prw-ticket-workflow linked to its copy: the row says installed and the switch is on.
    let copy = w.s.state().join("skills/prw-ticket-workflow");
    fs::create_dir_all(&copy).unwrap();
    fs::write(copy.join("SKILL.md"), SKILL).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&copy, skills.join("prw-ticket-workflow")).unwrap();
    let html = w.page("/settings/claude");
    assert!(on(&html, "ticket_workflow"), "{html}");
    let row = row_of(&html, "ticket_workflow");
    assert!(
        row.contains("Installed.")
            && row.contains("Your own ticket-workflow skill holds the team rules (TEAM.md)"),
        "{row}"
    );
    assert!(!row.contains("Not installed."), "{row}");

    // Off takes out only the prw- link; on puts it back. Your folder is the same bytes each time.
    let html = w.switch("ticket_workflow", false);
    assert!(!on(&html, "ticket_workflow"), "{html}");
    assert!(!skills.join("prw-ticket-workflow").exists());
    assert_eq!(bytes_under(&mine), before, "after off");
    assert!(mine.is_dir() && !mine.is_symlink());
    let html = w.switch("ticket_workflow", true);
    assert!(on(&html, "ticket_workflow"), "{html}");
    assert!(skills.join("prw-ticket-workflow").is_symlink());
    assert_eq!(bytes_under(&mine), before, "after off then on");
    assert!(mine.is_dir() && !mine.is_symlink());
    assert!(
        !w.claude("skill-backups").exists(),
        "nothing of yours was moved aside"
    );
    // The board's switch and its off do the same.
    w.switch("ticket_board", true);
    w.switch("ticket_board", false);
    w.switch("ticket_workflow", false);
    assert_eq!(bytes_under(&mine), before, "after the board");
}

fn how_it_works_reads_your_copy_else_the_release() {
    let w = World::new("{}");
    let html = w.page("/settings/claude/how?name=prw-ticket-workflow");
    assert!(
        html.contains("2 steps and 2 rules that apply throughout · from SKILL.md of the release"),
        "{html}"
    );
    assert!(
        html.contains("Read the ticket") && html.contains("Read the ticket and its parent first."),
        "{html}"
    );
    assert!(html.contains("Write the plan."), "{html}");
    assert!(
        html.contains("Rules") && html.contains("Keep it small."),
        "{html}"
    );
    assert!(
        html.contains("Before the steps") && html.contains("How a ticket gets delivered."),
        "{html}"
    );
    // Once it is installed, the panel reads your copy and says what you changed.
    w.switch("ticket_workflow", true);
    let mine = w.s.state().join("skills/prw-ticket-workflow/SKILL.md");
    let text = fs::read_to_string(&mine).unwrap();
    fs::write(
        &mine,
        format!("{text}\n## 3. Hand over\nSay what was done.\n"),
    )
    .unwrap();
    let html = w.page("/settings/claude/how?name=prw-ticket-workflow");
    assert!(
        html.contains(
            "3 steps and 2 rules that apply throughout · from SKILL.md of your installed copy"
        ),
        "{html}"
    );
    assert!(html.contains("Say what was done."));
    assert!(html.contains("differs from the release"), "{html}");
    // Open SKILL.md shows the file. There is no TEAM.md button: the team's rules are in your own ticket-workflow.
    assert!(html.contains("Open SKILL.md"), "{html}");
    assert!(!html.contains("TEAM.md"), "{html}");
    let said = w.post(
        "/settings/claude/reveal",
        &[("name", "prw-ticket-workflow"), ("file", "SKILL.md")],
    );
    assert!(said.contains("SKILL.md shown"), "{said}");
    let opened = w.opened();
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert!(
        opened[0].starts_with("reveal ")
            && opened[0].ends_with("skills/prw-ticket-workflow/SKILL.md"),
        "{opened:?}"
    );
    let refused = w.post(
        "/settings/claude/reveal",
        &[("name", "prw-pr-fix"), ("file", "TEAM.md")],
    );
    assert!(
        refused.contains("class=\"err\""),
        "no skill of PR Watch's has a TEAM.md to show: {refused}"
    );
    assert_eq!(w.opened().len(), 1, "a refused one opens nothing");
    // The board reads its README.
    let html = w.page("/settings/claude/how?name=ticketboard");
    assert!(
        html.contains("1 step and 0 rules that apply throughout · from the README of the board"),
        "{html}"
    );
    assert!(html.contains("The pane lists your stories."));
    assert_eq!(w.server.page("/settings/claude/how?name=nothing").code, 404);
    assert_eq!(w.server.page("/settings/claude/how?name=..%2Fx").code, 404);
}

fn the_rules_and_your_instructions_act_at_once() {
    let w = World::new(r#"{"repos": [{"repo": "acme/api", "name": "api"}]}"#);
    fs::create_dir_all(w.claude("")).unwrap();
    fs::write(
        w.claude("settings.json"),
        r#"{"permissions": {"allow": ["Bash(ls:*)"]}}"#,
    )
    .unwrap();
    // Jira's Test with no site anywhere asks for the site first.
    let said = w.post(
        "/settings/jira/test",
        &[("jira_email", "a@b.test"), ("jira_token", "x")],
    );
    assert!(said.contains("Write the Jira site first"), "{said}");
    // Permission rules: "Add them for me" adds the rule once, after a backup, keeping the rest.
    let html = w.page("/settings/claude");
    assert!(html.contains("Add them for me"), "{html}");
    let said = w.post("/settings/claude/rules", &[]);
    assert!(said.contains("Added to ~/.claude/settings.json"), "{said}");
    let allow = w.settings()["permissions"]["allow"].clone();
    assert_eq!(allow.as_array().unwrap().len(), 2, "{allow}");
    assert_eq!(allow[0], "Bash(ls:*)");
    let said = w.post("/settings/claude/rules", &[]);
    assert!(said.contains("already there"), "{said}");
    assert_eq!(
        w.settings()["permissions"]["allow"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        fs::read_dir(w.s.state().join("backups")).unwrap().count(),
        1
    );

    // Your instructions: add a text, edit it, add a skill, refuse a bad one, remove.
    let box_ = w.page("/settings/claude/instructions");
    assert!(
        box_.contains("Add text") && box_.contains("Add a file") && box_.contains("Add a skill"),
        "{box_}"
    );
    assert!(box_.contains("A guard refuses those commands"), "{box_}");
    let editor = w.page("/settings/claude/instructions?add=text");
    assert!(editor.contains("<textarea"), "{editor}");
    let listed = w.post(
        "/settings/claude/instructions/save",
        &[
            ("i_id", ""),
            ("i_kind", "text"),
            ("i_where", "api"),
            ("i_value", "Use AssertJ, never Hamcrest."),
        ],
    );
    assert!(
        listed.contains("Use AssertJ, never Hamcrest.")
            && !listed.contains("not one of your repos"),
        "{listed}"
    );
    assert!(
        listed.contains(r#"<span class="iw">api</span>"#),
        "{listed}"
    );
    let items = fs::read_to_string(w.s.state().join("instructions/list.json")).unwrap();
    assert!(items.contains("\"kind\": \"text\""), "{items}");
    let edit = w.page("/settings/claude/instructions?edit=1");
    assert!(
        edit.contains("Use AssertJ, never Hamcrest."),
        "the editor holds the text: {edit}"
    );
    let listed = w.post(
        "/settings/claude/instructions/save",
        &[
            ("i_id", "1"),
            ("i_kind", "text"),
            ("i_where", ""),
            ("i_value", "Prefer records."),
        ],
    );
    assert!(
        listed.contains("Prefer records.") && !listed.contains("AssertJ"),
        "{listed}"
    );
    let refused = w.post(
        "/settings/claude/instructions/save",
        &[
            ("i_id", ""),
            ("i_kind", "skill"),
            ("i_where", ""),
            ("i_value", "no-such-skill"),
        ],
    );
    assert!(
        refused.contains("No installed skill named no-such-skill"),
        "{refused}"
    );
    assert!(
        refused.contains("<select"),
        "the editor stays open: {refused}"
    );
    let gone = w.post("/settings/claude/instructions/remove", &[("i_id", "1")]);
    assert!(!gone.contains("Prefer records."), "{gone}");
    let items: Value = serde_json::from_str(
        &fs::read_to_string(w.s.state().join("instructions/list.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(items["items"].as_array().unwrap().len(), 0);
}

/// The phone sees Settings, but what changes this computer outside config.json answers on the Mac only.
fn the_phone_may_look_but_not_change() {
    let s = Sandbox::new(PRW);
    let network = s.state().join("network.json");
    fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let server = Server::start(
        &s,
        &[
            ("PRW_NETWORK", net.as_str()),
            ("PRW_PHONE_CLIENTS", "::1/128"),
        ],
    );
    assert_eq!(
        server.api("POST", "/api/phone", &json!({"on": true})).code,
        200
    );
    let to = format!("[::1]:{}", server.port);
    let origin = format!("http://{to}");
    let ask = |method: &str, path: &str| {
        let path = format!("{path}{}t={}", common::server::join(path), server.token);
        common::server::request(&to, &to, method, &path, &[("Origin", origin.as_str())], "")
    };
    for path in [
        "/settings/claude",
        "/settings/claude/instructions",
        "/settings/jira",
    ] {
        assert_eq!(ask("GET", path).code, 200, "{path}");
    }
    for path in [
        "/settings/claude/switch",
        "/settings/claude/rules",
        "/settings/claude/reveal",
        "/settings/claude/instructions/save",
        "/settings/claude/instructions/remove",
        "/settings/jira/login",
        "/settings/jira/test",
        "/settings/uninstall",
    ] {
        let reply = ask("POST", path);
        assert_eq!(reply.code, 403, "{path}: {}", reply.body);
        assert!(
            reply.body.contains("only on the computer itself"),
            "{path}: {}",
            reply.body
        );
    }
}
