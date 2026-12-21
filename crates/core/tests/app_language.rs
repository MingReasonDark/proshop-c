//! The app's words follow the system's languages: German labels for a German system, English for a
//! language the app has no words for, and a plugin's own words from its manifest's `locales`. (A
//! test of its own: the language is the whole program's, and the core's other tests read English.)

#![allow(clippy::expect_used, clippy::unwrap_used)]

use procraft_core::{Plugins, configure_app_language, tr, trf};

const VIEW_TOOLS: &str = "io.github.artcraftandroid.view-tools";

/// The name the Plugins page gives the view tools plugin the app comes with, read into a store of
/// its own in the language set now.
fn view_tools_name(case: &str) -> String {
    let dir = std::env::temp_dir().join(format!("procraft-app-language-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let plugins = Plugins::with_bundled(dir.to_string_lossy().into_owned());
    let name = plugins.plugins().into_iter().find(|p| p.id == VIEW_TOOLS).expect("it comes with the app").name;
    drop(plugins);
    let _ = std::fs::remove_dir_all(&dir);
    name
}

#[test]
fn the_system_s_languages_choose_the_app_s_words_and_a_plugin_s() {
    // a German system, its languages passed as Android, the iPad and the desktop pass them
    let table = configure_app_language(vec!["de-DE".to_owned(), "en-US".to_owned()]);
    assert_eq!(tr("Layers"), "Ebenen");
    assert_eq!(tr("Copy the layer"), "Ebene kopieren");
    assert_eq!(table.get("Layers").map(String::as_str), Some("Ebenen"), "the table Kotlin and Swift look up");
    assert_eq!(trf("Share as {0}", &[("0", &"PNG")]), "Als PNG teilen");
    // words not in the catalog yet show as written
    assert_eq!(tr("Words no catalog holds"), "Words no catalog holds");
    // a plugin's own words, from the locales of its manifest
    assert_eq!(view_tools_name("de"), "Ansichtswerkzeuge");

    // a language the app has no words for: English, the plugin's too
    let table = configure_app_language(vec!["xx-YY".to_owned()]);
    assert!(table.is_empty());
    assert_eq!(tr("Layers"), "Layers");
    assert_eq!(trf("Share as {0}", &[("0", &"PNG")]), "Share as PNG");
    assert_eq!(view_tools_name("xx"), "View tools");

    // the next language the system prefers that the app has words for; English when it comes first
    configure_app_language(vec!["xx-YY".to_owned(), "de-AT".to_owned()]);
    assert_eq!(tr("Layers"), "Ebenen");
    configure_app_language(vec!["en-GB".to_owned(), "de-DE".to_owned()]);
    assert_eq!(tr("Layers"), "Layers");
    assert_eq!(view_tools_name("en"), "View tools");
}
