const WAIT: i64 = 15 * 60;

#[derive(Debug, PartialEq, Eq)]
pub struct Stretch {
    pub seconds: i64,
    pub first: i64,
    pub last: i64,
}

impl Stretch {
    pub fn of(times: &[i64], from: i64) -> Option<Stretch> {
        let mut kept: Vec<i64> = times.iter().copied().filter(|at| *at >= from).collect();
        kept.sort_unstable();
        let (first, last) = (*kept.first()?, *kept.last()?);
        let seconds = kept
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .filter(|gap| *gap <= WAIT)
            .sum();
        Some(Stretch {
            seconds,
            first,
            last,
        })
    }
}

#[cfg(test)]
#[path = "tests/stretch.rs"]
mod tests;
