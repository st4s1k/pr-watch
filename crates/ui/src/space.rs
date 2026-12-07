const KB: u64 = 1024;

#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub total: u64,
    pub free: u64,
}

impl Space {
    pub fn parse(df: &str) -> Option<Space> {
        let mut cols = df.lines().nth(1)?.split_whitespace().skip(1);
        let total: u64 = cols.next()?.parse().ok()?;
        let free: u64 = cols.nth(1)?.parse().ok()?;
        Some(Space {
            total: total * KB,
            free: free * KB,
        })
    }

    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
}
