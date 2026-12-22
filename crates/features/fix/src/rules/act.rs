use prw_core::session::Kind;
use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_pr::call::WAITS_FOR_CALL;
use prw_pr::engine::PR;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ITEM, SAID};
use prw_pr::picture::Thread;
use prw_pr::pr::Pr;
use prw_store::checkouts::{FIX_STARTED, FIX_STOPPED};
use prw_store::decision::{Change, Decision, Move};
use prw_store::keep::{Say, SayEvent};
use prw_types::uncounted;

pub const SKIPPED_LOG: &str = "fixoff";
pub const BLOCKED_LOG: &str = "fixblocked";
pub const FAILED_LOG: &str = "fixfails";
pub const STARTS: u32 = 2;
pub const FAILS: u32 = 3;
pub const NET_WAITS_WHY: &str = "waits for the network";
pub const OWN_WAITS_WHY: &str = "waits for PR Watch's fix";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetNote {
    Back,
    Due,
    Waits,
    Other,
}

impl NetNote {
    pub fn parse(note: &str) -> Self {
        match note {
            "back" => Self::Back,
            "due" => Self::Due,
            "waits" => Self::Waits,
            _ => Self::Other,
        }
    }
}

pub struct TurnLogs {
    pub off: bool,
    pub blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnWorker {
    Fix,
    Other(String),
}

pub struct FixTurnSnap {
    pub key: String,
    pub job: String,
    pub auto_fix: bool,
    pub logs: TurnLogs,
    pub worker: Option<TurnWorker>,
    pub claimed_by: Option<String>,
    pub held_claim: Option<String>,
    pub holder_waiting: Option<bool>,
    pub silent: bool,
    pub started: u32,
    pub hands_over: bool,
    pub taken_at: Option<i64>,
    pub held_since: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnAction {
    Nothing,
    Log(String),
    TryHandOver,
    TakeHeld,
    StartOrAsk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartOrAskDecision {
    MoveYourCall(String),
    Start { next_count: u32 },
}

pub struct VoidReplySnap {
    pub id: i64,
    pub version: i64,
}

pub struct VoidItemSnap {
    pub id: String,
    pub version: i64,
}

pub struct VoidGuards {
    pub held: bool,
    pub fix_session_lives: bool,
}

pub struct VoidSnap {
    pub key: String,
    pub job: String,
    pub guards: VoidGuards,
    pub has_staged: bool,
    pub has_due_reply: bool,
    pub unanswered_non_call_threads: Vec<String>,
    pub written_replies: Vec<VoidReplySnap>,
    pub fixed_locally_items: Vec<VoidItemSnap>,
}

pub struct LocalWork {
    pub working: bool,
    pub unstaged: bool,
    pub staged_fixes: bool,
}

pub struct NothingToFixSnap {
    pub key: String,
    pub job: String,
    pub local: LocalWork,
    pub claimed_by: Option<String>,
    pub blocked_logged: bool,
    pub needs_fix: bool,
    pub has_call: bool,
    pub void_snap: VoidSnap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NothingToFixOutcome {
    Stay,
    ClaimBlocked(String),
    DoneNothingToFix,
    MoveYourCall(&'static str),
    Voided(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    Missing,
    Ended,
    Idle,
    Working,
    Other,
}

pub struct StopSessionSnap {
    pub state: SessionState,
    pub hears: bool,
    pub tell_stopped: bool,
}

pub struct NetStopSnap {
    pub id: String,
    pub pr_key: String,
    pub pr_state: Option<Pr>,
    pub pr_version: i64,
    pub pr_why: String,
    pub note: NetNote,
    pub pr_runs: bool,
    pub session: StopSessionSnap,
    pub cli_name: String,
}

pub struct OwnStopSnap {
    pub id: String,
    pub pr_key: String,
    pub pr_state: Option<Pr>,
    pub pr_version: i64,
    pub pr_why: String,
    pub pr_runs: bool,
    pub parsed: Option<OwnStopParsed>,
    pub is_fix_session: bool,
    pub session: StopSessionSnap,
    pub now: i64,
}

pub struct OwnStopParsed {
    pub is_back: bool,
    pub is_waits: bool,
    pub tried: Option<i64>,
    pub word: String,
}

impl OwnStopParsed {
    fn is_cooling_down(&self, now: i64, cooldown: i64) -> bool {
        self.tried
            .is_some_and(|tried| uncounted::awake(tried, now) < cooldown)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StalledAction {
    ClearNetNote,
    PutNetNote(&'static str),
    ClearOwnNote,
    SetOwnTold,
    SendNetGoOn { id: String, cli_name: String },
    SendOwnGoOn { id: String, word: String },
    Log(String),
}

pub struct ActRule;

impl ActRule {
    pub fn should_tell_holder(has_held: bool, silent: bool, session_is_fix: bool) -> bool {
        !(has_held && !silent && session_is_fix)
    }

    pub fn decide_turn(snap: &FixTurnSnap) -> Decision<TurnAction> {
        if !snap.auto_fix {
            return Self::log_once(
                SKIPPED_LOG,
                &snap.job,
                snap.logs.off,
                format!(
                    "{}: Auto-fix is off for this PR: the open work waits for you",
                    snap.key
                ),
            );
        }
        match &snap.worker {
            Some(TurnWorker::Other(other)) => {
                return Self::log_once(
                    BLOCKED_LOG,
                    &snap.job,
                    snap.logs.blocked,
                    format!("{}: {other} holds it: no fix session started", snap.key),
                );
            }
            Some(TurnWorker::Fix) => {
                return Decision {
                    changes: Vec::new(),
                    actions: vec![TurnAction::Nothing],
                };
            }
            None => {}
        }
        if let Some(who) = &snap.claimed_by {
            return Self::log_once(
                BLOCKED_LOG,
                &snap.job,
                snap.logs.blocked,
                format!(
                    "{}: claimed by {who}: the open work waits for {who}",
                    snap.key
                ),
            );
        }
        let takes = snap.silent && snap.holder_waiting == Some(false);
        if let Some(claim) = snap.held_claim.as_ref().filter(|_| !takes) {
            return Decision {
                changes: Vec::new(),
                actions: vec![TurnAction::Log(format!(
                    "{}: left alone: {claim}",
                    snap.key
                ))],
            };
        }
        let mut actions = Vec::new();
        if snap.started < STARTS && snap.hands_over {
            actions.push(TurnAction::TryHandOver);
        }
        if takes && snap.taken_at.is_none_or(|at| at < snap.held_since) {
            actions.push(TurnAction::TakeHeld);
        }
        actions.push(TurnAction::StartOrAsk);
        Decision {
            changes: Vec::new(),
            actions,
        }
    }

    fn log_once(
        kind: &'static str,
        job: &str,
        already: bool,
        line: String,
    ) -> Decision<TurnAction> {
        if already {
            return Decision {
                changes: Vec::new(),
                actions: vec![TurnAction::Nothing],
            };
        }
        Decision {
            changes: vec![Change::NoteText {
                kind,
                key: job.into(),
                value: "1".into(),
            }],
            actions: vec![TurnAction::Log(line)],
        }
    }

    pub fn decide_start_or_ask(
        started: u32,
        restarted: bool,
        ended_fixes: &str,
    ) -> StartOrAskDecision {
        let count = started + u32::from(restarted);
        if count >= STARTS {
            StartOrAskDecision::MoveYourCall(format!("{count} {ended_fixes}"))
        } else {
            StartOrAskDecision::Start {
                next_count: count + 1,
            }
        }
    }

    pub fn decide_started_ok(job: &str, next_count: u32) -> Decision<()> {
        Decision {
            changes: vec![
                Change::NoteText {
                    kind: FIX_STARTED,
                    key: job.into(),
                    value: next_count.to_string(),
                },
                Change::Clear {
                    kind: FAILED_LOG,
                    key: job.into(),
                },
            ],
            actions: Vec::new(),
        }
    }

    pub fn decide_failed_start(job: &str, failed_before: u32, why: &str) -> Decision<String> {
        let failed = failed_before + 1;
        if failed < FAILS {
            return Decision {
                changes: vec![Change::NoteText {
                    kind: FAILED_LOG,
                    key: job.into(),
                    value: failed.to_string(),
                }],
                actions: Vec::new(),
            };
        }
        Decision {
            changes: vec![Change::Clear {
                kind: FAILED_LOG,
                key: job.into(),
            }],
            actions: vec![format!("{FIX_STOPPED} {FAILS} times: {why}")],
        }
    }

    pub fn decide_void_unpushed(snap: &VoidSnap) -> Decision<()> {
        if snap.guards.held
            || snap.guards.fix_session_lives
            || snap.has_staged
            || snap.has_due_reply
        {
            return Decision::default();
        }
        let mut changes = Vec::new();
        for thread_id in &snap.unanswered_non_call_threads {
            let item_key = format!("{}/{thread_id}", snap.key);
            changes.push(Change::Clear {
                kind: SAID,
                key: item_key.clone(),
            });
            changes.push(Change::Clear {
                kind: Thread::SAID_FOR,
                key: item_key,
            });
        }
        for reply in &snap.written_replies {
            changes.push(Change::Move(Move {
                tbl: Say::TABLE,
                key: Say::reply_key(&snap.key, reply.id),
                event: SayEvent::Drop.word(),
                by: Who::App,
                why: "the fix never reached a push".into(),
                job_kind: None,
                read: reply.version,
            }));
        }
        for item in &snap.fixed_locally_items {
            changes.push(Change::Move(Move {
                tbl: ITEM,
                key: format!("{}/{}", snap.key, item.id),
                event: ItemEvent::Unstage.word(),
                by: Who::App,
                why: snap.job.clone(),
                job_kind: None,
                read: item.version,
            }));
        }
        Decision {
            changes,
            actions: Vec::new(),
        }
    }

    pub fn decide_nothing_to_fix(snap: &NothingToFixSnap) -> (Decision<()>, NothingToFixOutcome) {
        if snap.local.working || snap.local.unstaged || snap.local.staged_fixes {
            return (Decision::default(), NothingToFixOutcome::Stay);
        }
        if let Some(who) = &snap.claimed_by {
            let line = format!(
                "{}: claimed by {who}: the open work waits for {who}",
                snap.key
            );
            let changes = if snap.blocked_logged {
                Vec::new()
            } else {
                vec![Change::NoteText {
                    kind: BLOCKED_LOG,
                    key: snap.job.clone(),
                    value: "1".into(),
                }]
            };
            return (
                Decision {
                    changes,
                    actions: Vec::new(),
                },
                NothingToFixOutcome::ClaimBlocked(line),
            );
        }
        if !snap.needs_fix {
            return (Decision::default(), NothingToFixOutcome::DoneNothingToFix);
        }
        if snap.has_call {
            return (
                Decision::default(),
                NothingToFixOutcome::MoveYourCall(WAITS_FOR_CALL),
            );
        }
        let void = Self::decide_void_unpushed(&snap.void_snap);
        let voided = !void.changes.is_empty();
        (void, NothingToFixOutcome::Voided(voided))
    }

    pub fn network_note_due(seen_at: Option<i64>, now: i64) -> bool {
        seen_at == Some(now)
    }
}

pub struct StalledRule;

impl StalledRule {
    pub fn enter_fixing_move(
        key: &str,
        state: Option<Pr>,
        version: i64,
        why: &str,
        event: &'static str,
    ) -> Option<Change> {
        let amber = state == Some(Pr::YourCall) && matches!(why, NET_WAITS_WHY | OWN_WAITS_WHY);
        if !amber {
            return None;
        }
        Some(Change::Move(Move {
            tbl: PR,
            key: key.into(),
            event,
            by: Who::App,
            why: "the session works again".into(),
            job_kind: Some(Kind::Fix.word()),
            read: version,
        }))
    }

    pub fn decide_net_stop(
        snap: &NetStopSnap,
        back_event: &'static str,
        call_event: &'static str,
    ) -> Decision<StalledAction> {
        if snap.pr_runs {
            return Decision::default();
        }
        let mut decision = Decision::default();
        if snap.note == NetNote::Back {
            if snap.session.state != SessionState::Missing {
                if let Some(mv) = Self::enter_fixing_move(
                    &snap.pr_key,
                    snap.pr_state,
                    snap.pr_version,
                    &snap.pr_why,
                    back_event,
                ) {
                    decision.changes.push(mv);
                }
            }
            decision.actions.push(StalledAction::ClearNetNote);
            return decision;
        }
        if snap.session.state == SessionState::Missing {
            decision.actions.push(StalledAction::ClearNetNote);
            return decision;
        }
        if snap.session.state == SessionState::Ended {
            if let Some(mv) = Self::enter_fixing_move(
                &snap.pr_key,
                snap.pr_state,
                snap.pr_version,
                &snap.pr_why,
                back_event,
            ) {
                decision.changes.push(mv);
            }
            decision.actions.push(StalledAction::ClearNetNote);
            return decision;
        }
        match snap.note {
            NetNote::Due => {
                if let Some(mv) = Self::enter_fixing_move(
                    &snap.pr_key,
                    snap.pr_state,
                    snap.pr_version,
                    &snap.pr_why,
                    back_event,
                ) {
                    decision.changes.push(mv);
                }
                if snap.session.state == SessionState::Idle
                    && snap.session.hears
                    && !snap.session.tell_stopped
                {
                    decision.actions.push(StalledAction::SendNetGoOn {
                        id: snap.id.clone(),
                        cli_name: snap.cli_name.clone(),
                    });
                }
            }
            NetNote::Waits if snap.session.state == SessionState::Idle => {
                if snap.pr_state == Some(Pr::Fixing) {
                    decision.changes.push(Change::Move(Move {
                        tbl: PR,
                        key: snap.pr_key.clone(),
                        event: call_event,
                        by: Who::App,
                        why: NET_WAITS_WHY.into(),
                        job_kind: None,
                        read: snap.pr_version,
                    }));
                    decision.actions.push(StalledAction::Log(format!(
                        "{}: {NET_WAITS_WHY}",
                        snap.pr_key
                    )));
                }
            }
            NetNote::Waits if snap.session.state == SessionState::Working => {
                if let Some(mv) = Self::enter_fixing_move(
                    &snap.pr_key,
                    snap.pr_state,
                    snap.pr_version,
                    &snap.pr_why,
                    back_event,
                ) {
                    decision.changes.push(mv);
                }
                decision.actions.push(StalledAction::PutNetNote("told"));
            }
            NetNote::Back | NetNote::Waits | NetNote::Other => {}
        }
        decision
    }

    pub fn decide_own_stop(
        snap: &OwnStopSnap,
        back_event: &'static str,
        call_event: &'static str,
        cooldown: i64,
    ) -> Decision<StalledAction> {
        if snap.pr_runs {
            return Decision::default();
        }
        let mut decision = Decision::default();
        let Some(mark) = &snap.parsed else {
            decision.actions.push(StalledAction::ClearOwnNote);
            return decision;
        };
        if mark.is_back {
            if snap.is_fix_session {
                if let Some(mv) = Self::enter_fixing_move(
                    &snap.pr_key,
                    snap.pr_state,
                    snap.pr_version,
                    &snap.pr_why,
                    back_event,
                ) {
                    decision.changes.push(mv);
                }
            }
            let keeps_try = snap.is_fix_session && mark.is_cooling_down(snap.now, cooldown);
            decision.actions.push(if keeps_try {
                StalledAction::SetOwnTold
            } else {
                StalledAction::ClearOwnNote
            });
            return decision;
        }
        if !snap.is_fix_session {
            decision.actions.push(StalledAction::ClearOwnNote);
            return decision;
        }
        if snap.session.state == SessionState::Ended {
            if let Some(mv) = Self::enter_fixing_move(
                &snap.pr_key,
                snap.pr_state,
                snap.pr_version,
                &snap.pr_why,
                back_event,
            ) {
                decision.changes.push(mv);
            }
            decision.actions.push(StalledAction::ClearOwnNote);
            return decision;
        }
        if !mark.is_waits {
            return decision;
        }
        if snap.session.state == SessionState::Working {
            if let Some(mv) = Self::enter_fixing_move(
                &snap.pr_key,
                snap.pr_state,
                snap.pr_version,
                &snap.pr_why,
                back_event,
            ) {
                decision.changes.push(mv);
            }
            decision.actions.push(StalledAction::SetOwnTold);
            return decision;
        }
        if snap.session.state != SessionState::Idle {
            return decision;
        }
        if snap.pr_state == Some(Pr::Fixing) {
            decision.changes.push(Change::Move(Move {
                tbl: PR,
                key: snap.pr_key.clone(),
                event: call_event,
                by: Who::App,
                why: OWN_WAITS_WHY.into(),
                job_kind: None,
                read: snap.pr_version,
            }));
            decision.actions.push(StalledAction::Log(format!(
                "{}: {OWN_WAITS_WHY}",
                snap.pr_key
            )));
            return decision;
        }
        if snap.pr_state != Some(Pr::YourCall) || snap.pr_why != OWN_WAITS_WHY {
            return decision;
        }
        if mark.is_cooling_down(snap.now, cooldown) {
            return decision;
        }
        if snap.session.hears && !snap.session.tell_stopped {
            decision.actions.push(StalledAction::SendOwnGoOn {
                id: snap.id.clone(),
                word: mark.word.clone(),
            });
        }
        decision
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
