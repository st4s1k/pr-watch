use super::CheckRun;
use crate::HostError;

#[derive(Debug)]
pub struct MainRuns(pub Result<Vec<CheckRun>, HostError>);

impl Default for MainRuns {
    fn default() -> MainRuns {
        MainRuns(Ok(Vec::new()))
    }
}
