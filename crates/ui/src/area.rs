// The coloured area under a chart's line. egui_plot's `Line::fill` drops the stretches of line outside the window, and
// the area under them with it; `FilledArea` does not.
use egui::{Color32, Rgba};
use egui_plot::{FilledArea, PlotUi};

/// The coloured area under a chart's line
pub struct Area;

impl Area {
    /// The area from `foot` up to the points, in `colour` at `alpha`, as `Line::fill` drew it
    pub fn under(p: &mut PlotUi<'_>, pts: &[[f64; 2]], foot: f64, colour: Color32, alpha: f32) {
        let xs: Vec<f64> = pts.iter().map(|q| q[0]).collect();
        let tops: Vec<f64> = pts.iter().map(|q| q[1].max(foot)).collect();
        let floor = vec![foot; xs.len()];
        let fill = Rgba::from(colour).to_opaque().multiply(alpha);
        p.add(
            FilledArea::new("", &xs, &floor, &tops)
                .fill_color(Color32::from(fill))
                .allow_hover(false),
        );
    }
}
