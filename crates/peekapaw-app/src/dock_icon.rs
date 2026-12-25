//! The icon the running macOS app shows in the Dock: the selected cat.

use peekapaw_ui_protocol::SettingsSnapshot;

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../../../resources/icons/app/", $name, ".png")).as_slice()
    };
}

/// A PNG of the active cat, or of the grey one while another model is active.
pub fn dock_icon(snapshot: &SettingsSnapshot) -> &'static [u8] {
    let cat = snapshot
        .active_model
        .as_ref()
        .filter(|_| snapshot.active_model_is_cat)
        .map_or("grey", |model| &model.id);
    icon(cat, snapshot.cat.icon_forehead_spot)
}

fn icon(cat: &str, forehead_spot: bool) -> &'static [u8] {
    match (cat, forehead_spot) {
        ("calico", true) => icon!("calico"),
        ("calico", false) => icon!("calico-plain"),
        ("tuxedo", true) => icon!("tuxedo"),
        ("tuxedo", false) => icon!("tuxedo-plain"),
        ("siamese", true) => icon!("siamese"),
        ("siamese", false) => icon!("siamese-plain"),
        ("cheese", true) => icon!("cheese"),
        ("cheese", false) => icon!("cheese-plain"),
        (_, true) => icon!("grey"),
        (_, false) => icon!("grey-plain"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, path::Path};

    #[test]
    fn every_cat_has_its_own_two_icons_and_other_models_the_grey_ones() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/icons/app");
        let mut seen = BTreeSet::new();
        for cat in crate::model_listing::CAT_MODEL_IDS {
            for (forehead_spot, suffix) in [(true, ""), (false, "-plain")] {
                let file = std::fs::read(directory.join(format!("{cat}{suffix}.png")));
                assert_eq!(icon(cat, forehead_spot), file.expect("icon file"));
                assert!(seen.insert(icon(cat, forehead_spot)));
            }
        }
        assert_eq!(icon("standard", true), icon("grey", true));
        assert_eq!(icon("standard", false), icon("grey", false));
    }
}
