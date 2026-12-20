pub use prw_answers::myprs::{
    parts, Band, Card, CardAuto, CardColour, CardFold, CardMark, CardReview, CardStep, Count,
    Cover, Fact, FoldLine, FoldMark, FoldOpens, FoldOwner, FoldPress, FoldRow, Go, Group,
    HoldCondition, HoldPr, MarkChoice, MyPrs, Piece, PlanCriterion, PressAsk, ReplyLine, ReplyPart,
    ReplyThread, ReviewCriteria, ReviewCriterion, RowMark, Run, RunState, RunStep, SoftFold,
    StoppedInfo, Sub, Tell, TellMove, TicketClaim, TicketStop, Watched,
};
use prw_ui::theme::Tone;
use prw_ui::widgets::Mark;
use serde::{Deserialize, Deserializer};

pub(crate) fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

pub trait RowMarkUi {
    fn mark(self) -> Mark;
}

impl RowMarkUi for RowMark {
    fn mark(self) -> Mark {
        match self {
            RowMark::Crit => Mark::Diamond,
            RowMark::Major | RowMark::Act => Mark::Ring(Tone::Amber),
            RowMark::Run => Mark::Ring(Tone::Blue),
            RowMark::Other => Mark::Hollow,
        }
    }
}

pub struct PieceView;

impl PieceView {
    pub fn to_ui(piece: &Piece) -> prw_ui::inline::Piece {
        match piece {
            Piece::Text { text } => prw_ui::inline::Piece::Text(text.clone()),
            Piece::Code { text } => prw_ui::inline::Piece::Code(text.clone()),
            Piece::Bold { pieces } => {
                prw_ui::inline::Piece::Bold(pieces.iter().map(Self::to_ui).collect())
            }
        }
    }
}

pub trait CardUi {
    fn tone(&self) -> Tone;
    fn mark(&self) -> Mark;
}

impl CardUi for Card {
    fn tone(&self) -> Tone {
        match self.colour {
            CardColour::Amber => Tone::Amber,
            CardColour::Red => Tone::Red,
            CardColour::Blue => Tone::Blue,
            CardColour::Green => Tone::Green,
            CardColour::Grey => Tone::Muted,
            CardColour::Other => Tone::Plain,
        }
    }

    fn mark(&self) -> Mark {
        match self.mark {
            CardMark::You => Mark::Ring(Tone::Amber),
            CardMark::Fix => Mark::Ring(Tone::Red),
            CardMark::Run => Mark::Ring(Tone::Blue),
            CardMark::Other => Mark::Hollow,
        }
    }
}
