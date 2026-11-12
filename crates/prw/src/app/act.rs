//! `App::act`: the word dispatch. Each arm is one call on the file that owns the action's words.
use prw_core::action::Action;
use prw_core::daily;
use prw_core::wire::{Args, Reply};
use prw_push::checkout::Press;

use super::App;
use crate::{
    cards, chatwords, errorwords, fixwords, flowwords, follow, installwords, mergewords, passwords,
    pushwords, rebasewords, reviewwords, sessions, settingswords, state, tickets, ticketwords,
    updatewords, watchwords, words,
};

impl App {
    pub(super) fn act(self, args: &Args, command: &[String], action: Action) -> Reply {
        let (state_dir, registry) = (self.state_dir.as_path(), &self.registry);
        match action {
            Action::Version => Ok(words::version(args)),
            Action::Db => words::db(state_dir, args),
            Action::Paths => Ok(words::paths(state_dir, args)),
            Action::Tables => Ok(words::tables(state_dir, registry, args)),
            Action::State(said) => state::run(state_dir, registry, args, said),
            Action::Flow(said) => flowwords::run(state_dir, registry, args, said),
            Action::Check => self.check_once(args),
            Action::LogsRotate => words::rotate(state_dir),
            Action::LogsOpen(name) => follow::open_log(state_dir, name),
            Action::EventsFollow => follow::events(state_dir),
            Action::Report { text, number } => errorwords::report(state_dir, args, text, number),
            Action::Errors => errorwords::errors(state_dir, args),
            Action::ErrorsAck(ids) => errorwords::acknowledge(state_dir, args, ids),
            Action::Health => errorwords::health(state_dir, registry, args),
            Action::Daily => daily::run(state_dir, registry),
            Action::Serve => self.serve(args),
            Action::Quit => prw_serve::quit(state_dir),
            Action::Press(button) => prw_serve::press(state_dir, button, args.json()),
            Action::Cards => cards::run(state_dir, registry, args),
            Action::Host(id) => sessions::host(state_dir, args, id, command),
            Action::Attach(id) => sessions::attach(state_dir, id),
            Action::Send { id, text } => sessions::send(state_dir, id, &text.join(" ")),
            Action::Screen(id) => sessions::screen(state_dir, args, id),
            Action::Sessions => sessions::list(state_dir, args),
            Action::ChatSessions(said) => chatwords::sessions(state_dir, said),
            Action::SessionsStart(kind) => sessions::start_job(state_dir, args, kind),
            Action::SessionsRestart { id, text } => {
                sessions::restart(state_dir, id, &text.join(" "))
            }
            Action::SessionsTell { pr, text } => sessions::tell(state_dir, pr, &text.join(" ")),
            Action::Chat(said) => chatwords::chat(state_dir, args, said),
            Action::TicketDraft(said) => chatwords::ticket_draft(state_dir, said),
            Action::ReadRefs(said) => settingswords::read_refs(state_dir, args, said),
            Action::Read(said) => chatwords::read(state_dir, said),
            Action::Event { id, word } => sessions::event(state_dir, id, word),
            Action::SessionStart => sessions::session_start(state_dir, registry, args),
            Action::GuardWords(kind) => prw_guard::kind_words(args, kind),
            Action::MacWaits => prw_guard::mac_waits(state_dir, args),
            Action::Checkout(pr) => pushwords::checkout(state_dir, registry, pr),
            Action::CheckoutKeep(pr) => {
                pushwords::checkout_press(state_dir, registry, pr, Press::Keep)
            }
            Action::CheckoutThrow(pr) => {
                pushwords::checkout_press(state_dir, registry, pr, Press::Throw)
            }
            Action::FixesStaged(pr) => pushwords::fixes_staged(state_dir, registry, args, pr),
            Action::Reply { pr, id, text } => {
                pushwords::reply(state_dir, registry, args, (pr, id), &text.join(" "))
            }
            Action::ReplyDrop { pr, id, text } => {
                pushwords::reply_drop(state_dir, registry, (pr, id), text)
            }
            Action::PrEdit(pr) => pushwords::pr_edit(state_dir, registry, args, pr),
            Action::Switch { key, name, value } => pushwords::switch(state_dir, key, name, value),
            Action::Conflict(said) => rebasewords::run(state_dir, registry, args, said),
            Action::Fix(said) => fixwords::run(state_dir, registry, args, said),
            Action::ReviewQueue(said) => reviewwords::run(state_dir, registry, said),
            Action::Review(said) => passwords::run(state_dir, registry, args, said),
            Action::Merge(said) => mergewords::run(state_dir, registry, args, said),
            Action::Jira(said) => prw_jira::run(state_dir, args, said),
            Action::Ticketboard(said) => prw_ticketboard::run(state_dir, said),
            Action::Tickets => tickets::run(state_dir, args),
            Action::Ticket(said) => ticketwords::run(state_dir, registry, args, said),
            Action::NotifyTest => settingswords::notify_test(),
            Action::AutoReviewHours(said) => settingswords::hours(state_dir, said),
            Action::Switches { repo, number } => {
                settingswords::pr_switches(state_dir, args, repo, number)
            }
            Action::Config(key) => settingswords::config(state_dir, key),
            Action::Rules => settingswords::rules(args),
            Action::InstallOldFiles => installwords::old_files(state_dir, args),
            Action::InstallSwitch => installwords::switch(state_dir, registry, args),
            Action::Install => installwords::install(state_dir, args),
            Action::Uninstall => installwords::uninstall(state_dir, args),
            Action::Setup => installwords::setup(state_dir),
            Action::Watch(said) => watchwords::run(state_dir, said),
            Action::Update(said) => updatewords::run(state_dir, args, said),
            Action::WritingCheck(paths) => prw_writing::run(paths),
        }
    }
}
