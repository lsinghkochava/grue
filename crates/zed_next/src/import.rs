//! Brings the user's stock Zed setup over the first time Zed Next starts.

use anyhow::{Context as _, Result};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// The look is Zed Next's own, so these stay behind.
const LOOK_SETTINGS: [&str; 7] = [
    "theme",
    "buffer_font_family",
    "buffer_font_size",
    "buffer_line_height",
    "ui_font_family",
    "ui_font_size",
    "colorize_brackets",
];
const CONFIG_ENTRIES: [&str; 6] = [
    "keymap.json",
    "tasks.json",
    "debug.json",
    "AGENTS.md",
    "snippets",
    "themes",
];
const SETTINGS_FILE: &str = "settings.json";
const EXTENSIONS: &str = "extensions/installed";

/// Where one app keeps its files.
pub struct AppDirs {
    /// Settings, keymap and themes.
    pub config: PathBuf,
    /// Extensions and databases.
    pub data: PathBuf,
}

/// What the import did.
#[derive(Debug, PartialEq, Eq)]
pub enum ImportOutcome {
    /// The setup was copied over.
    Imported,
    /// Zed Next has settings already, so nothing was touched.
    AlreadySetUp,
    /// There is no stock Zed setup on this machine.
    NothingToImport,
}

/// Copies settings, keymap, snippets, themes and extensions. Never writes to `from`.
pub fn import_from_zed(from: &AppDirs, to: &AppDirs) -> Result<ImportOutcome> {
    if to.config.join(SETTINGS_FILE).exists() {
        return Ok(ImportOutcome::AlreadySetUp);
    }
    let settings = match fs::read_to_string(from.config.join(SETTINGS_FILE)) {
        Ok(settings) => settings,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(ImportOutcome::NothingToImport);
        }
        Err(error) => return Err(error).context("reading Zed's settings"),
    };

    for entry in CONFIG_ENTRIES {
        copy(
            &from.config.join(entry),
            &to.config.join(entry),
            Links::CopyContents,
        )?;
    }
    // A preview of our themes was once tried in stock Zed. It would shadow the built-in ones.
    let preview = to.config.join("themes/zed-next.json");
    if preview.exists() {
        fs::remove_file(preview)?;
    }
    copy(
        &from.data.join(EXTENSIONS),
        &to.data.join(EXTENSIONS),
        Links::Keep,
    )?;

    // Written last: its presence is what says the import is complete.
    fs::create_dir_all(&to.config)?;
    fs::write(
        to.config.join(SETTINGS_FILE),
        without_look_settings(&settings),
    )?;
    Ok(ImportOutcome::Imported)
}

#[derive(Clone, Copy, PartialEq)]
enum Links {
    /// A development extension links to its source folder.
    Keep,
    /// Editing a linked file would change stock Zed's too.
    CopyContents,
}

/// Drops the settings that would bring stock Zed's look along and leaves the rest of the file,
/// comments included, as it was.
pub fn without_look_settings(settings: &str) -> String {
    let mut settings = settings.to_string();
    for key in LOOK_SETTINGS {
        if settings_json::find_value_range_in_json_text(&settings, &[key]).is_some() {
            let (range, replacement) =
                settings_json::replace_value_in_json_text(&settings, &[key], 2, None, None);
            settings.replace_range(range, &replacement);
        }
    }
    settings
}

fn copy(from: &Path, to: &Path, links: Links) -> Result<()> {
    let metadata = match links {
        Links::Keep => fs::symlink_metadata(from),
        Links::CopyContents => fs::metadata(from),
    };
    let metadata = match metadata {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("reading {from:?}")),
    };
    if metadata.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()), links)?;
        }
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if metadata.is_symlink() {
        if fs::symlink_metadata(to).is_ok() {
            fs::remove_file(to)?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
        return Ok(());
    }
    fs::copy(from, to).with_context(|| format!("copying {from:?}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const SETTINGS: &str = r#"// My settings
{
  "theme": { "mode": "dark", "light": "One Light", "dark": "Catppuccin" },
  // Keep this one.
  "icon_theme": "Material Icon Theme",
  "buffer_font_family": "Menlo",
  "buffer_font_size": 12,
  "buffer_line_height": "standard",
  "ui_font_family": "Menlo",
  "ui_font_size": 16,
  "languages": {
    "Go": { "tab_size": 8, "theme": "nested keys are not ours" },
  },
  "colorize_brackets": true,
}
"#;

    struct Setup {
        _root: tempfile::TempDir,
        from: AppDirs,
        to: AppDirs,
    }

    fn setup() -> Setup {
        let root = tempfile::tempdir().unwrap();
        let dirs = |name: &str| AppDirs {
            config: root.path().join(name).join("config"),
            data: root.path().join(name).join("data"),
        };
        Setup {
            from: dirs("zed"),
            to: dirs("next"),
            _root: root,
        }
    }

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
    }

    #[test]
    fn keeps_everything_but_the_look() {
        let kept = without_look_settings(SETTINGS);
        let parsed: Value = serde_json_lenient::from_str(&kept).unwrap();
        assert_eq!(
            parsed,
            json!({
                "icon_theme": "Material Icon Theme",
                "languages": {
                    "Go": { "tab_size": 8, "theme": "nested keys are not ours" }
                }
            })
        );
        assert!(kept.contains("// My settings"));
        assert!(kept.contains("// Keep this one."));
    }

    #[test]
    fn copies_keymap_extensions_and_snippets() {
        let Setup { from, to, _root } = setup();
        write(from.config.join("settings.json"), SETTINGS);
        let files = [
            "keymap.json",
            "tasks.json",
            "snippets/go.json",
            "themes/mine.json",
        ];
        for file in files {
            write(from.config.join(file), file);
        }
        write(from.config.join("themes/zed-next.json"), "an early preview");
        write(
            from.data.join("extensions/installed/go/extension.toml"),
            "go",
        );
        write(from.data.join("db/0-stable/db.sqlite"), "private");
        std::os::unix::fs::symlink("/some/source", from.data.join("extensions/installed/dev"))
            .unwrap();

        assert_eq!(
            import_from_zed(&from, &to).unwrap(),
            ImportOutcome::Imported
        );

        for file in files {
            assert_eq!(read(to.config.join(file)), file);
        }
        assert_eq!(
            read(to.data.join("extensions/installed/go/extension.toml")),
            "go"
        );
        assert_eq!(
            fs::read_link(to.data.join("extensions/installed/dev")).unwrap(),
            Path::new("/some/source")
        );
        assert!(!to.data.join("db").exists());
        assert!(!to.config.join("themes/zed-next.json").exists());
    }

    #[test]
    fn linked_config_becomes_a_copy_of_its_own() {
        let Setup { from, to, _root } = setup();
        let dotfiles = _root.path().join("dotfiles");
        write(dotfiles.join("keymap.json"), "theirs");
        write(dotfiles.join("settings.json"), SETTINGS);
        write(dotfiles.join("snippets/go.json"), "go");
        fs::create_dir_all(&from.config).unwrap();
        for name in ["keymap.json", "settings.json", "snippets"] {
            std::os::unix::fs::symlink(dotfiles.join(name), from.config.join(name)).unwrap();
        }

        import_from_zed(&from, &to).unwrap();

        write(to.config.join("keymap.json"), "ours");
        write(to.config.join("snippets/go.json"), "ours");
        assert_eq!(read(dotfiles.join("keymap.json")), "theirs");
        assert_eq!(read(dotfiles.join("snippets/go.json")), "go");
    }

    #[test]
    fn never_runs_twice() {
        let Setup { from, to, _root } = setup();
        write(from.config.join("settings.json"), SETTINGS);
        write(from.config.join("keymap.json"), "theirs");
        write(to.config.join("settings.json"), "{}");

        assert_eq!(
            import_from_zed(&from, &to).unwrap(),
            ImportOutcome::AlreadySetUp
        );
        assert_eq!(read(to.config.join("settings.json")), "{}");
        assert!(!to.config.join("keymap.json").exists());
    }

    #[test]
    fn finishes_an_import_that_was_cut_short() {
        let Setup { from, to, _root } = setup();
        write(from.config.join("settings.json"), SETTINGS);
        write(from.config.join("keymap.json"), "whole");
        write(to.config.join("keymap.json"), "ha");

        assert_eq!(
            import_from_zed(&from, &to).unwrap(),
            ImportOutcome::Imported
        );
        assert_eq!(read(to.config.join("keymap.json")), "whole");
    }

    #[test]
    fn starts_clean_without_zed() {
        let Setup { from, to, _root } = setup();
        assert_eq!(
            import_from_zed(&from, &to).unwrap(),
            ImportOutcome::NothingToImport
        );
        assert!(!to.config.exists());
    }

    #[test]
    fn leaves_the_source_alone() {
        let Setup { from, to, _root } = setup();
        let settings = from.config.join("settings.json");
        write(settings.clone(), SETTINGS);
        let modified = fs::metadata(&settings).unwrap().modified().unwrap();

        import_from_zed(&from, &to).unwrap();

        assert_eq!(read(settings.clone()), SETTINGS);
        assert_eq!(
            fs::metadata(&settings).unwrap().modified().unwrap(),
            modified
        );
    }
}
