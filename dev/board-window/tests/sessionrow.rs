use eframe::egui::{self, Context, FontId};
use prw_dev::sessionrow::*;

#[test]
fn middle_gives_the_whole_path_when_it_fits_then_first_and_last_then_nothing() {
    let path = "~/.pr-watch/checkouts/.dev/web-API-8124";
    let ctx = Context::default();
    ctx.run_pass(egui::RawInput::default(), |ctx| {
        let font = FontId::proportional(14.0);
        let w = |s: &str| width(ctx, s, &font);
        assert_eq!(middle(ctx, path, &font, w(path)), path);
        assert_eq!(
            middle(ctx, path, &font, w(path) - 1.0),
            "~/.pr-watch/…/web-API-8124"
        );
        assert_eq!(
            middle(ctx, path, &font, w("…/web-API-8124")),
            "…/web-API-8124"
        );
        assert_eq!(middle(ctx, path, &font, 1.0), "");
        assert_eq!(middle(ctx, "", &font, 100.0), "");
    })
    .drop_without_applying_deltas();
}
