//! Words that the covered screen and the window share.

use crate::{monitor, setup};

/// A display's name as it is shown. The names Meridian gives are stored in English, and are
/// written into profiles that way.
pub fn display_name(name: &str) -> String {
    if name == monitor::BUILT_IN {
        return fl!("built-in-display");
    }
    match name.strip_prefix("Display (").and_then(|n| n.strip_suffix(')')) {
        Some(make) => fl!("display-of-maker", make = make),
        None => name.into(),
    }
}

/// A setup's name as it is shown. The one Meridian makes is stored in English.
pub fn setup_name(name: &str) -> String {
    if name == setup::BEFORE {
        fl!("setup-before")
    } else {
        name.into()
    }
}

pub fn adjusting() -> String {
    fl!("adjusting")
}

pub fn red() -> String {
    fl!("red")
}

pub fn green() -> String {
    fl!("green")
}

pub fn blue() -> String {
    fl!("blue")
}

pub fn brightness() -> String {
    fl!("brightness")
}

pub fn continue_label() -> String {
    fl!("continue")
}

pub fn no_color_controls() -> String {
    fl!("no-color-controls")
}

pub fn disk_full() -> String {
    fl!("disk-full")
}
