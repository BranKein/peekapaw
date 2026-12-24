//! Resolving the model packages this build ships.

use super::*;

#[cfg(target_os = "macos")]
#[test]
fn bundled_preset_models_resolve_from_contents_resources() {
    assert_eq!(
        bundled_preset_root(Path::new(
            "/Applications/peekapaw.app/Contents/MacOS/bongocat-app"
        )),
        Some(PathBuf::from(
            "/Applications/peekapaw.app/Contents/Resources/models"
        ))
    );
    assert_eq!(
        bundled_preset_root(Path::new("/tmp/target/release/bongocat-app")),
        None
    );
}

#[test]
fn executable_relative_preset_models_resolve_next_to_a_product_executable() {
    assert_eq!(
        executable_relative_preset_root(Path::new("/Applications/peekapaw/bongocat-app.exe")),
        Some(PathBuf::from("/Applications/peekapaw/resources/models"))
    );
}
