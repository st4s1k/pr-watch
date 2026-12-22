pub struct Capital;

impl Capital {
    pub fn first(text: &str) -> String {
        let mut letters = text.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    }
}

pub fn capital(text: &str) -> String {
    Capital::first(text)
}

#[cfg(test)]
#[path = "tests/capital.rs"]
mod tests;
