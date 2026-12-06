use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::conversationid::ConversationId;
use crate::plan::Plan;
use crate::process::Failed;
use crate::session::EnvError;
use crate::statedir::StateDir;
use crate::turn::Turn;
use crate::{PlanError, TurnError};

use super::guardreply::GuardReply;
use super::guardverdict::GuardVerdict;
use super::hookpayload::HookPayload;
use super::hookreply::HookReply;
use super::limithit::{LimitHit, LimitSource};
use super::logentry::LogEntry;
use super::loginstatus::LoginStatus;
use super::models::Models;
use super::ownpath::OwnPath;
use super::providererror::ProviderError;
use super::providerinfo::ProviderInfo;
use super::runcommand::RunCommand;
use super::stream::StreamEvent;
use super::tools::Tools;
use super::usagegroup::UsageGroup;

pub const MESSAGE_LIMIT: u64 = 120;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Provider: Send + Sync {
    fn info(&self) -> &'static ProviderInfo;
    fn program(&self) -> Result<PathBuf, EnvError>;
    fn login_status(&self, state: &StateDir) -> LoginStatus;
    fn models(&self, state: &StateDir) -> Models;

    fn trust(&self, folder: &Path) -> Result<(), EnvError>;
    fn new_session_id(&self) -> Result<Option<ConversationId>, EnvError>;
    fn command<'a>(&self, run: &'a RunCommand<'a>) -> Vec<String>;
    fn deliver_message(&self, conversation_id: Option<&ConversationId>, text: &str) -> bool;
    fn message(&self, dir: &Path, prompt: &str, name: &str) -> Result<String, Failed>;
    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError>;

    fn read_hook(&self, payload: &Value) -> HookPayload;
    fn hook_reply<'a>(&self, reply: &'a HookReply<'a>) -> Option<String>;

    fn guard_command(&self, prw: &Path, limits: &Value) -> String;
    fn guard_hook_settings(&self, command: &str) -> String;
    fn guard_reply(&self, outcome: Result<Result<GuardVerdict, String>, ()>) -> GuardReply;
    fn parse_tool(&self, payload: &Value, cwd: PathBuf) -> Tools;
    fn owns_path(
        &self,
        kind: OwnPath,
        resolved: &Path,
        cwd: &Path,
        session: Option<&ConversationId>,
    ) -> bool;
    fn scratchpad_folder(
        &self,
        cwd: &Path,
        session: Option<&ConversationId>,
    ) -> Option<PathBuf>;

    fn conversation_log(&self, folder: &Path, id: &ConversationId) -> Option<PathBuf>;
    fn parse_log(&self, text: &str) -> Vec<LogEntry>;
    fn parse_stream_line(&self, line: &str, parent: &str) -> Option<StreamEvent>;
    fn memory_folder(&self, start: &Path) -> Option<PathBuf>;

    fn plan(&self) -> Result<Plan, PlanError>;
    fn usage_groups(&self, state: &StateDir) -> Result<Vec<UsageGroup>, ProviderError>;
    fn limit_hit<'a>(&self, source: &'a LimitSource<'a>) -> Option<LimitHit>;
}
