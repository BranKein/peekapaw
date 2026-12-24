//! The source of available plugins is fixed by the build environment.
use bongocat_config::BuildEnvironment;
use bongocat_plugin_service::PluginSource;
use std::path::Path;

/// Development-only directory containing locally built plugin packages.
///
/// Production never reads a local directory. Development may name the output of
/// the in-repository packaging tool. With no override, `just dev` builds the
/// host-platform packages and catalog under `target/plugin-dev`.
const DEVELOPMENT_DIRECTORY_VARIABLE: &str = "BONGOCAT_PLUGIN_DEV_DIRECTORY";

pub(crate) fn source() -> PluginSource {
    match bongocat_app::BUILD_ENVIRONMENT {
        BuildEnvironment::Development => {
            let packages = std::env::var_os(DEVELOPMENT_DIRECTORY_VARIABLE)
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| {
                    Path::new(env!("CARGO_MANIFEST_DIR"))
                        .ancestors()
                        .nth(2)
                        .expect("workspace root")
                        .join("target/plugin-dev/plugins")
                });
            PluginSource::Development {
                catalog: packages.join("catalog.json"),
                packages,
            }
        }
        // peekapaw publishes no signed plugin catalog of its own, and BongoCat's is
        // not its to use. Switch to `PluginSource::Production` with
        // `PLUGIN_CATALOG_URL` and an own `plugin.pub` once one exists (ADR-0104).
        BuildEnvironment::Production => PluginSource::InstalledOnly,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sources_are_fixed_and_environment_isolated() {
        match source() {
            PluginSource::Development { catalog, packages } => {
                assert!(catalog.ends_with(std::path::Path::new(
                    "target/plugin-dev/plugins/catalog.json"
                )));
                assert!(packages.ends_with("target/plugin-dev/plugins"));
            }
            PluginSource::InstalledOnly => assert_eq!(
                bongocat_app::BUILD_ENVIRONMENT,
                BuildEnvironment::Production
            ),
            PluginSource::Production { .. } => panic!("no catalog is published yet"),
        }
    }

    #[test]
    fn the_development_plugin_directory_is_an_explicit_build_input() {
        assert_eq!(
            DEVELOPMENT_DIRECTORY_VARIABLE,
            "BONGOCAT_PLUGIN_DEV_DIRECTORY"
        );
        assert!(!DEVELOPMENT_DIRECTORY_VARIABLE.starts_with("BONGOCAT_APP_"));
    }
}
