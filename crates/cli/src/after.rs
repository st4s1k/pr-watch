use prw_pr::engine::Ctx;
use prw_sessions::afterword::AfterWord;
use prw_types::failure::Reply;
use prw_types::prkey::PrKey;

pub struct MergeAfterWord;

impl MergeAfterWord {
    pub fn run(ctx: &mut Ctx, pr: &PrKey, key: &str) -> Reply {
        AfterWord::run(ctx, pr, key)
    }
}
