use prw_answers::actions::{SwitchKind, SwitchPress};
use prw_settings::switches::SWITCHES;

#[test]
fn switch_kind_enum_covers_every_settings_switch_one_to_one() {
    assert_eq!(SwitchKind::ALL.len(), SWITCHES.len());
    for kind in SwitchKind::ALL {
        assert!(
            prw_settings::switches::Switch::find(kind.id()).is_some(),
            "missing settings switch for {}",
            kind.id()
        );
    }
    for def in SWITCHES {
        assert_eq!(
            SwitchKind::parse_id(def.id).map(SwitchKind::id),
            Some(def.id),
            "SwitchKind missing {}",
            def.id
        );
    }
    let press = SwitchPress {
        kind: SwitchKind::AutoReview,
        on: false,
        repo: Some("billing".into()),
        from_panel: false,
    };
    assert_eq!(press.audit_word(), "repo-auto-review-off");
}
