use super::Settings;

#[derive(Default)]
pub struct Opts<'a> {
    pub size: String,
    pub retry: bool,
    pub settings: Option<Settings>,
    pub plans: Vec<String>,
    pub before: Vec<String>,
    pub ends: String,
    pub item: String,
    pub over: Option<&'a mut dyn FnMut() -> bool>,
}

impl Opts<'_> {
    pub fn second_look() -> impl FnMut() -> bool {
        let mut looks = 0;
        move || {
            looks += 1;
            looks > 1
        }
    }
}
