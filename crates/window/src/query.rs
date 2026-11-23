// A value in an address's query, as every read of `prw serve` writes it.

pub struct Query;

impl Query {
    /// `value` with everything but letters, digits and `-._~` as `%XX`, so a repo's `/` and a stray `&` stay in it.
    pub fn encoded(value: &str) -> String {
        value
            .bytes()
            .map(|byte| match byte {
                b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'.' | b'_' | b'~' => {
                    (byte as char).to_string()
                }
                other => format!("%{other:02X}"),
            })
            .collect()
    }
}
