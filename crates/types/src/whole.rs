use num_traits::ToPrimitive;

pub struct Whole;

impl Whole {
    pub fn of(number: f64) -> i64 {
        let end = if number > 0.0 {
            i64::MAX
        } else if number < 0.0 {
            i64::MIN
        } else {
            0
        };
        number.to_i64().unwrap_or(end)
    }
}
