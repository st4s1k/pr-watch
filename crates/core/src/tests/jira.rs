use super::Fail;
use crate::reach::Reach;

fn failed(status: Option<u16>) -> Fail {
    Fail::Failed {
        status,
        line: "why".into(),
    }
}

#[test]
fn only_a_400_a_413_and_a_422_refuse_the_words_themselves() {
    for status in [400, 413, 422] {
        assert!(failed(Some(status)).refuses_the_words(), "{status}");
    }
    for status in [401, 403, 404, 409, 429, 500, 503] {
        assert!(!failed(Some(status)).refuses_the_words(), "{status}");
    }
    let network = Fail::Network {
        reach: Reach::Lost,
        line: "why".into(),
    };
    for fail in [failed(None), network, Fail::Refused("why".into())] {
        assert!(!fail.refuses_the_words(), "{fail:?}");
    }
}
