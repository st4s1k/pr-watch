use prw_core::action::{Button, FixButton, ReviewButton};
use prw_core::branches::Branches;
use prw_core::caller::Caller;
use prw_core::claudecli::ClaudeCli;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::log::{self, Logs};
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::session::sessionhost::SessionHost;
use prw_core::statedir::StateDir;
use prw_fix::press::Press as FixPress;
use prw_fix::Fixes;
use prw_merge::checks::{CheckParts, CheckSession, Checks};
use prw_merge::merge::Merge;
use prw_pr::engine::Ctx;
use prw_rebase::Rebases;
use prw_reviews::{Close, Found, Press as ReviewPress};
use prw_settings::switches::Switch;
use serde_json::{json, Value};

use crate::app::App;

pub struct CardButtons;

impl CardButtons {
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir, button: Button) -> Option<(bool, Value)> {
        let line = Self::switch_line(&button).filter(|_| FixPress::flips(ctx.conn, &button));
        let (ok, body) = Self::press(ctx, state_dir, button)?;
        if let Some(line) = line.filter(|_| ok) {
            let by = Caller::of(ctx.conn).by();
            Logs::new(state_dir).line(log::SETTINGS, &format!("{line} ({by})"));
        }
        Some((ok, body))
    }

    fn switch_line(button: &Button) -> Option<String> {
        let (id, pr, on) = button.switch()?;
        let name = Switch::find(id)?.name;
        let way = Button::on_word(on);
        Some(format!("card switch: {name} {way} for {pr}"))
    }

    fn press(ctx: &mut Ctx, state_dir: &StateDir, button: Button) -> Option<(bool, Value)> {
        let said = |(ok, message): (bool, String)| (ok, json!({"ok": ok, "message": message}));
        match button {
            Button::RebaseNow { keys, ask } => {
                let git = GitCli::find().map_err(|why| why.to_string());
                let github = Github::find().map_err(|why| why.to_string());
                let host = SessionHost::new(state_dir);
                let jira = Jira::open(state_dir).ok();
                let rebases = git.as_ref().map_err(String::as_str).and_then(|git| {
                    github.as_ref().map_err(String::as_str).map(|gh| Rebases {
                        state_dir,
                        git,
                        reads: gh,
                        writes: gh,
                        branches: gh,
                        account: gh,
                        sessions: &host,
                        programs: &HostPrograms,
                        claude: &ClaudeCli,
                        notifier: &HostNotifier,
                        jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
                    })
                });
                Some(prw_rebase::now::Pressed::press(ctx, rebases, &keys, ask))
            }
            Button::ConflictSolve(pr) => {
                let git = GitCli::find().map_err(|why| why.to_string());
                let github = Github::find().map_err(|why| why.to_string());
                let host = SessionHost::new(state_dir);
                let jira = Jira::open(state_dir).ok();
                let rebases = git.as_ref().map_err(String::as_str).and_then(|git| {
                    github.as_ref().map_err(String::as_str).map(|gh| Rebases {
                        state_dir,
                        git,
                        reads: gh,
                        writes: gh,
                        branches: gh,
                        account: gh,
                        sessions: &host,
                        programs: &HostPrograms,
                        claude: &ClaudeCli,
                        notifier: &HostNotifier,
                        jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
                    })
                });
                Some(said(prw_rebase::conflict::ConflictJob::press(
                    ctx, rebases, &pr,
                )))
            }
            Button::CheckRerun { pr, check } => {
                let github = Github::find().map_err(|why| why.to_string());
                Some(said(Checks::press(
                    ctx,
                    &pr,
                    check,
                    github.as_ref().ok().map(|gh| gh as &dyn PrReads),
                    github
                        .as_ref()
                        .map(|gh| gh as &dyn PrWrites)
                        .map_err(String::as_str),
                )))
            }
            Button::CheckAgain(pr) => {
                let git = GitCli::find().ok();
                let github = Github::find().ok();
                let host = SessionHost::new(state_dir);
                let jira = Jira::open(state_dir).ok();
                let parts = CheckParts {
                    git: git.as_ref().map(|git| git as &dyn Git),
                    branches: github.as_ref().map(|gh| gh as &dyn Branches),
                    sessions: &host,
                    programs: &HostPrograms,
                    claude: &ClaudeCli,
                    notifier: &HostNotifier,
                    jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
                };
                Some(said(
                    CheckSession {
                        key: &pr.to_string(),
                    }
                    .again(ctx, &parts),
                ))
            }
            Button::MergeAgain(pr) => Some(said(Merge::again(ctx, &pr.to_string()))),
            Button::Fix(button) => Some(said(Self::fix(ctx, state_dir, button))),
            Button::Review(button) => Some(Self::review(ctx, state_dir, button)),
            Button::Loop(_)
            | Button::Quit
            | Button::RevealLog(_)
            | Button::RevealLogs
            | Button::SupportBundle
            | Button::TakeWatcher
            | Button::PauseNoteSeen
            | Button::EndRogue(_)
            | Button::Settings(_) => None,
        }
    }

    pub(crate) fn held(app: &App, button: Button) -> Option<(bool, Value)> {
        let shared = &app.shared;
        shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            Self::run(&mut ctx, &shared.state_dir, button)
        })
    }

    fn fix(ctx: &mut Ctx, state_dir: &StateDir, button: FixButton) -> (bool, String) {
        let host = SessionHost::new(state_dir);
        let git = GitCli::find().map_err(|why| why.to_string());
        let github = Github::find().map_err(|why| why.to_string());
        let jira = Jira::open(state_dir).ok();
        let fixes = git.as_ref().map_err(String::as_str).and_then(|git| {
            github.as_ref().map_err(String::as_str).map(|gh| Fixes {
                state_dir,
                git,
                reads: gh,
                writes: gh,
                branches: gh,
                sessions: &host,
                programs: &HostPrograms,
                claude: &ClaudeCli,
                notifier: &HostNotifier,
                jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
            })
        });
        match button {
            FixButton::Send { pr, ids } => FixPress::send(ctx, state_dir, &host, &pr, &ids),
            FixButton::AutoFix { pr, on } => FixPress::switch(ctx, state_dir, &pr, on),
            FixButton::AutoPush { pr, on } => FixPress::push_switch(ctx, state_dir, &pr, on),
            FixButton::Tell { pr, how } => FixPress::tell_row(ctx, state_dir, fixes, &pr, how),
            FixButton::Push(pr) => FixPress::push(ctx, state_dir, fixes, &pr),
            FixButton::MarkReady(pr) => FixPress::mark_ready(ctx, state_dir, fixes, &pr),
        }
    }

    fn review(ctx: &mut Ctx, state_dir: &StateDir, button: ReviewButton) -> (bool, Value) {
        let host = SessionHost::new(state_dir);
        let press = ReviewPress::of(state_dir, &host, &HostPrograms, &ClaudeCli, &HostNotifier);
        let said = match button {
            ReviewButton::Now(pr) => press.now(ctx, &pr),
            ReviewButton::QuietMove(pr) => press.quiet(ctx, &pr, false),
            ReviewButton::QuietBack(pr) => press.quiet(ctx, &pr, true),
            ReviewButton::MarkFinding { pr, id, mark, why } => {
                let close = Close::of(state_dir, &host, &HostPrograms);
                Found::mark(ctx, state_dir, &close, &pr, id, mark, why)
            }
            ReviewButton::Stop(pr) => press.stop(ctx, &pr),
            ReviewButton::Close(pr) => press.close(ctx, &pr),
            ReviewButton::Pause(pr) => press.pause(ctx, &pr),
            ReviewButton::Resume(pr) => press.resume(ctx, &pr),
            ReviewButton::Busy { pr, how, always } => press.busy(ctx, &pr, how, always),
            ReviewButton::Order { keys, reset, moved } => press.order(ctx, &keys, reset, moved),
            ReviewButton::AtOnce { queue, n, ack } => press.at_once(ctx, queue, n, ack),
        };
        let mut body = json!({"ok": said.ok, "message": said.message});
        for (name, value) in said.extra.as_object().into_iter().flatten() {
            body[name] = value.clone();
        }
        (said.ok, body)
    }
}
