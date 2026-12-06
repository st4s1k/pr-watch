use super::logcall::LogCall;
use super::logresult::LogResult;
use super::logtokens::LogTokens;
use super::logwho::LogWho;

#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    pub who: LogWho,
    pub at: Option<i64>,
    pub at_raw: String,
    pub text: String,
    pub thoughts: Vec<String>,
    pub calls: Vec<LogCall>,
    pub results: Vec<LogResult>,
    pub api_error: bool,
    pub error_code: String,
    pub meta: bool,
    pub sidechain: bool,
    pub tokens: Option<LogTokens>,
}
