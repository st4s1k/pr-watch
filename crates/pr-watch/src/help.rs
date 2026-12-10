use prw_action::action::Word;
use prw_cli::help::WordList;
use prw_core::session::Tool;

pub struct OwnWords;

impl OwnWords {
    const ALLOWED: [Word; 17] = [
        Word::Review,
        Word::ReviewNow,
        Word::ReviewMine,
        Word::ReviewStop,
        Word::QueueOrder,
        Word::AutoReviewHours,
        Word::Waiting,
        Word::MergeAfter,
        Word::Report,
        Word::Libfile,
        Word::Config,
        Word::Writing,
        Word::Jira,
        Word::Read,
        Word::Guard,
        Word::Event,
        Word::Version,
    ];

    pub const LIST: WordList = WordList {
        tool: Tool::PrWatch,
        listed: |word| Self::ALLOWED.contains(&word),
        switches: None,
    };
}
