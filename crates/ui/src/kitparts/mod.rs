mod buttons;
mod choices;
mod controls;
mod data;
mod dialogs;
mod displays;
mod grounds;
mod load;
mod surfaces;

use crate::kit::Part;

pub fn all() -> Vec<Box<dyn Part>> {
    let mut parts = Vec::new();
    parts.extend(buttons::all());
    parts.extend(controls::all());
    parts.extend(displays::all());
    parts.extend(dialogs::all());
    parts.extend(data::all());
    parts.extend(load::all());
    parts.extend(surfaces::all());
    parts.extend(grounds::all());
    parts
}
