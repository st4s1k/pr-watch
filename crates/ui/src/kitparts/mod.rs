// Built-in UI kit entries for every visual part of `prw-ui`, split into focused modules by part role.
mod buttons;
mod choices;
mod controls;
mod data;
mod dialogs;
mod displays;

use crate::kit::Part;

/// Every visual part shipped by `prw-ui`, in catalog display order
pub fn all() -> Vec<Box<dyn Part>> {
    let mut parts = Vec::new();
    parts.extend(buttons::all());
    parts.extend(controls::all());
    parts.extend(displays::all());
    parts.extend(dialogs::all());
    parts.extend(data::all());
    parts
}
