use prw_answers::myprs::MyPrs;
use prw_answers::queue::QueueAnswer;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

#[cfg_attr(test, mockall::automock)]
pub trait CardParts {
    fn ticket(&self, key: &str) -> Result<String, Failure>;
    fn pr(&self, pr: &PrKey) -> Result<String, Failure>;
    fn my_prs(&self) -> Result<MyPrs, Failure>;
    fn queue(&self) -> Result<QueueAnswer, Failure>;
    fn sessions(&self, keys: &[String], prs: &[String]) -> Result<Vec<String>, Failure>;
    fn actions(&self) -> Vec<String>;
}
