use egui::{Color32, Rgba};
use egui_plot::{FilledArea, PlotUi};

pub struct Area;

impl Area {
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

    pub fn between(
        p: &mut PlotUi<'_>,
        low: &[[f64; 2]],
        high: &[[f64; 2]],
        colour: Color32,
        alpha: f32,
    ) {
        let len = low.len().min(high.len());
        if len < 2 {
            return;
        }
        let xs: Vec<f64> = high[..len].iter().map(|q| q[0]).collect();
        let floors: Vec<f64> = low[..len].iter().map(|q| q[1]).collect();
        let tops: Vec<f64> = high[..len].iter().map(|q| q[1]).collect();
        let fill = Rgba::from(colour).to_opaque().multiply(alpha);
        p.add(
            FilledArea::new("", &xs, &floors, &tops)
                .fill_color(Color32::from(fill))
                .allow_hover(false),
        );
    }
}
