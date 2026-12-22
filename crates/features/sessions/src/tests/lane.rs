use prw_pr::engine::Ctx;
use prw_store::store::SqlError;
use prw_types::failure::Failure;

use super::*;

struct BrokenDatabase;

impl CtxLane for BrokenDatabase {
    fn read<T>(&self, _: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
        Err(Failure::from(SqlError::InvalidQuery))
    }

    fn write<T: Send + 'static>(
        &self,
        _: impl FnOnce(&mut Ctx) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        Err(Failure::from(SqlError::InvalidQuery))
    }
}

#[test]
fn a_database_error_of_the_lane_below_stays_a_database_error() {
    let lane = OfCtx(&BrokenDatabase);

    for answer in [lane.read(|_| ()), lane.write(|_| ())] {
        assert!(matches!(answer, Err(Error::DbFailure(_))), "{answer:?}");
    }
}
