use prw_store::repoturn::RepoTurn;
use prw_store::store::AsRx;
use prw_types::TicketKey;

use crate::leftcheckout::{LeftCheckout, Stage};
use crate::WorkError;

pub struct TakenUp<'a> {
    pub folder: String,
    pub(crate) left: Option<LeftCheckout>,
    _turn: RepoTurn<'a>,
}

impl<'a> TakenUp<'a> {
    pub(crate) fn of(
        conn: &impl AsRx,
        turn: RepoTurn<'a>,
        ticket: &TicketKey,
    ) -> Result<Self, WorkError> {
        let mut left = LeftCheckout::at(conn, &turn.ticket_place(ticket))?;
        if let Some(half) = left.take_if(|left| left.stage == Stage::Removing) {
            left = Some(Self::cleared(conn, &turn, half)?);
        }
        Ok(Self {
            folder: turn.for_ticket(ticket)?.display().to_string(),
            left,
            _turn: turn,
        })
    }

    fn cleared(
        conn: &impl AsRx,
        turn: &RepoTurn<'_>,
        half: LeftCheckout,
    ) -> Result<LeftCheckout, WorkError> {
        if half.folder.exists() && !half.holds_someone(conn)? {
            if let Some(own) = turn.finish_drop(&half.folder)? {
                let place = half.folder;
                return Err(WorkError::HalfRemoved { place, own });
            }
        }
        Ok(half.in_stage(Stage::Whole))
    }
}
