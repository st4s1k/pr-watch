pub use prw_ui::whole::Whole;

pub struct WholeNumber;

impl WholeNumber {
    pub fn text(n: f64) -> String {
        if n.fract() == 0.0 && n.abs() < 1e15 {
            format!("{}", Whole::of(n))
        } else {
            n.to_string()
        }
    }
}
