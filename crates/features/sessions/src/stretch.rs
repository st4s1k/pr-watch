//! The time a session worked, from the times of the entries of its Claude log.

/// A stretch with no entry for longer than this is a wait, and counts nothing.
const WAIT: i64 = 15 * 60;

/// The time of the entries from `from` on.
#[derive(Debug, PartialEq, Eq)]
pub struct Stretch {
    pub seconds: i64,
    /// The first and the last entry counted.
    pub first: i64,
    pub last: i64,
}

impl Stretch {
    /// The seconds between neighbouring entries at or after `from`, leaving out every gap longer than a wait. None when
    /// no entry is at or after `from`; one entry alone is 0 seconds.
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
