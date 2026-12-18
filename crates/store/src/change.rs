use crate::store::Db;

pub trait DbChange: Send + 'static {
    type Answer: Send + 'static;

    fn apply(self, db: &mut Db) -> Self::Answer;
}
