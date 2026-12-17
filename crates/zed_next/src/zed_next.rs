//! What makes this fork Zed Next, kept apart from upstream's code.

mod import;
mod system;

pub use import::{AppDirs, ImportOutcome, import_from_zed, without_look_settings};
pub use system::system_reduces_motion;

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    #[test]
    fn defaults_match_design() {
        let defaults: Value = serde_json_lenient::from_str(&settings::default_settings()).unwrap();
        for (key, expected) in [
            ("theme", json!("Zed Next Midnight")),
            ("buffer_font_family", json!(".AppleSystemUIFontMonospaced")),
            ("buffer_font_size", json!(13.5)),
            ("buffer_line_height", json!({"custom": 1.85})),
            ("ui_font_family", json!(".SystemUIFont")),
            ("ui_font_size", json!(14)),
            ("colorize_brackets", json!(false)),
            ("auto_update", json!(false)),
        ] {
            assert_eq!(defaults[key], expected, "{key}");
        }
        assert_eq!(defaults["telemetry"]["diagnostics"], false);
        assert_eq!(defaults["telemetry"]["metrics"], false);
    }
}
