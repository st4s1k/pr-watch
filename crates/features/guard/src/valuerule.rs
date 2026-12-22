#[derive(Clone, Copy)]
pub(crate) enum ValueRule {
    Any,
    NonOption,
    Digits,
    SignedDigits,
    SignedDecimal,
    PercentFormat,
    PsFields,
    PsPids,
    LoadNone,
}

impl ValueRule {
    pub(crate) fn accepts(self, value: &str) -> bool {
        match self {
            Self::Any => !value.is_empty(),
            Self::NonOption => !value.is_empty() && !value.starts_with('-'),
            Self::Digits => is_number(value.strip_prefix('-').unwrap_or(value)),
            Self::SignedDigits => is_number(value.strip_prefix(['+', '-']).unwrap_or(value)),
            Self::SignedDecimal => {
                let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
                let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
                is_number(whole) && is_number(fraction)
            }
            Self::PercentFormat => value.contains('%'),
            Self::PsFields => {
                !value.is_empty()
                    && value.split(',').all(|part| {
                        let (name, header) = part.split_once('=').unwrap_or((part, ""));
                        !name.is_empty()
                            && name.chars().all(|c| c.is_ascii_lowercase() || c == '%')
                            && header.chars().all(|c| c.is_ascii_alphanumeric())
                    })
            }
            Self::PsPids => value.split(',').all(is_number),
            Self::LoadNone => value == "LoadRestrictionsNone",
        }
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}
