use std::collections::BTreeSet;

use prw_core::cli::provider::Provider;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use super::{Act, LastLook, Look, Pulse, Step, Told, SKILL_TRY};
use crate::end::End;
use crate::handover::Handover;
use crate::judge::Judge;
use crate::lane::Lane;
use crate::launch::{Launcher, Started};
use crate::options::{Job, Pass};
use crate::planhold::PlanHold;
use crate::record::Record;
use crate::sender::{Sender, Sent};
use crate::skillcheck;
use crate::Error;
use prw_core::session::Kind;

static LAST_LOOK: LastLook = LastLook::never();

pub struct Reach<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
}

impl Reach<'_> {
    pub fn run(&self, lane: &impl Lane) -> bool {
        self.run_at(lane, &LAST_LOOK, clock::now())
    }

    pub fn run_at(&self, lane: &impl Lane, last_look: &LastLook, now: i64) -> bool {
        if !last_look.begin(now) {
            return false;
        }
        uncounted::tick();
        let looked = {
            let _span = tracing::info_span!(target: "spans", "tick.look").entered();
            lane.read(|db| Pulse::look_on(db, self.state_dir, now))
        };
        let Look { acts, unread } = match looked.flatten() {
            Ok(look) => look,
            Err(why) => {
                let line = format!("the sessions could not be looked at: {why}");
                last_look.say_unread(BTreeSet::from([line]));
                return true;
            }
        };
        last_look.say_unread(unread.iter().map(ToString::to_string).collect());
        let _span = tracing::info_span!(target: "spans", "tick.acts").entered();
        let (notes, calls): (Vec<Act>, Vec<Act>) = acts.into_iter().partition(Pulse::is_db_only);
        if !notes.is_empty() {
            lane.write(move |db| {
                for act in notes {
                    if Pulse::is_current(db, &act) {
                        Pulse::apply_db(db, act);
                    }
                }
            })
            .or_log("pulse notes");
        }
        for act in calls {
            self.call(lane, act, now);
        }
        true
    }

    pub(crate) fn launch_look(&self, id: &str, text: &str, why: &str) -> Result<bool, Error> {
        let job = Job {
            kind: Kind::Watch,
            repo: "",
            pr: "",
            ticket: id,
            folder: None,
            input: text,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        let started = Launcher::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
        )
        .start(&job)?;
        if let Started::Started(judge) = started {
            log::action(&format!("{id}: a look at it started ({judge}): {why}"));
            return Ok(true);
        }
        Ok(false)
    }

    fn end(&self) -> End<'_> {
        End::of(self.state_dir, self.sessions, self.programs)
    }

    pub(super) fn call(&self, lane: &impl Lane, act: Act, now: i64) {
        match act {
            Act::Log(..)
            | Act::Beat(..)
            | Act::SessionBeat(..)
            | Act::Clear(..)
            | Act::Count(..) => {}
            Act::Nudge(session, sign, items) => {
                match Sender::new(self.state_dir, self.sessions)
                    .send(&session, &Pulse::message(sign, &items))
                {
                    Ok(Sent::NotNow(_)) => {}
                    Ok(Sent::Typed) => {
                        log::action(&format!("{}: told: {}", session.id, sign.says()));
                        lane.write(move |db| Pulse::keep_nudge(db, &session, sign, now))
                            .or_log("nudge notes");
                    }
                    Err(why) => log::action(&format!(
                        "{}: the message to its {} session broke: {why}",
                        session.id,
                        sign.word()
                    )),
                }
            }
            Act::Look(session, sign) => {
                let step = match Judge::wake_through(self, lane, &session, sign, now) {
                    Ok(true) => Step::Looked,
                    Ok(false) => Step::GivenUp,
                    Err(why) => {
                        log::action(&format!("{}: the look at it broke: {why}", session.id));
                        return;
                    }
                };
                let told = Told {
                    sign,
                    at: now,
                    step,
                };
                lane.write(move |db| Pulse::put_told_on(db, &session, told))
                    .or_log("pulse sign note");
            }
            Act::UnknownSkill(session, refused) => self.unknown_skill(lane, &session, refused),
            Act::CloseJudge(session) => {
                self.end()
                    .close_in(lane, &session)
                    .or_log("close judge session");
            }
            Act::SubscriptionRefused(session, why) => {
                self.subscription_refused(lane, &session, &why, now);
            }
        }
    }

    fn subscription_refused(&self, lane: &impl Lane, session: &Record, refusal: &str, now: i64) {
        let state_dir = self.state_dir.clone();
        let cli = session.cli;
        let refusal_s = refusal.to_string();
        lane.write(move |db| {
            PlanHold::record_refusal(db, &state_dir, cli, &refusal_s, now)
                .or_log("provider refusal note");
        })
        .or_log("provider refusal note");
        let ended_why = format!("{} cannot use its subscription: {refusal}", cli.name());
        self.end().finish_host(&session.hosted());
        let id = session.id.clone();
        let why_s = ended_why.clone();
        lane.write(move |db| {
            crate::event::Event::clear_asking(db, &id);
            Record::end_as(db, &id, &why_s).or_log("end refused session");
        })
        .or_log("end refused session");
        let can_continue = lane
            .read(|db| Handover::can_continue_read(db, self.state_dir, session, now))
            .ok()
            .flatten()
            .is_some();
        if can_continue {
            let launcher = Launcher::of(
                self.state_dir,
                self.sessions,
                self.programs,
                self.claude,
                self.notifier,
            );
            if launcher
                .resume_with(&session.id, session.go_on_words())
                .is_ok()
            {
                return;
            }
        }
        if !session.pr.is_empty() {
            let pr = session.pr.clone();
            let why_s = ended_why.clone();
            lane.write(move |db| {
                prw_store::door::ParkedLine {
                    tbl: prw_pr::engine::PR,
                    key: &pr,
                    line: &why_s,
                }
                .park(db)
                .or_log("park refused session");
            })
            .or_log("park refused session");
        }
        log::action(&format!("{}: {ended_why}", session.id));
    }

    fn unknown_skill(&self, lane: &impl Lane, session: &Record, refused: usize) {
        let Some(skill) = skillcheck::first_of(session.kind) else {
            return;
        };
        let name = prw_guard::KindWords::skill_name(skill, session.cli);
        let again = lane
            .read(|db| Pulse::skill_tried(db, session))
            .ok()
            .flatten()
            .is_some();
        self.end()
            .close_in(lane, session)
            .or_log("close unknown-skill session");
        let id = session.id.to_string();
        if again {
            let line = format!("unknown skill {name}, started again and still unknown");
            log::action(&format!("{}: {line}", session.id));
            skillcheck::Plugin::of(self.state_dir).report(
                session,
                &name,
                "started again and still unknown",
            );
            if !session.pr.is_empty() {
                let pr = session.pr.clone();
                lane.write(move |db| {
                    prw_store::door::ParkedLine {
                        tbl: prw_pr::engine::PR,
                        key: &pr,
                        line: &line,
                    }
                    .park(db)
                    .or_log("park unknown skill");
                })
                .or_log("park unknown skill");
            }
            return;
        }
        let tried = format!(
            "{}:{refused}",
            session
                .conversation
                .as_ref()
                .map_or("", prw_types::ConversationId::as_str)
        );
        lane.write(move |db| {
            prw_store::keep::Keep::on(db)
                .note_put(SKILL_TRY, &id, &tried)
                .or_log("skill try note");
        })
        .or_log("skill try note");
        log::action(&format!(
            "{}: unknown skill {name}, started again",
            session.id
        ));
        let hear = format!("Use the {name} skill.");
        if let Err(why) = Launcher::resume_only(
            self.state_dir,
            self.sessions,
            self.programs,
            &session.id,
            &hear,
        ) {
            log::action(&format!("{}: starting again broke: {why}", session.id));
        }
    }
}
