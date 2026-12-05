#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProviderPrompt {
    Ready,
    Pick,
    None,
}
