use crate::theme::ThemeId;
use fiches_i18n::LanguageChoice;
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Persistent TUI preferences stored under `$XDG_CONFIG_HOME/fiches/tui.json`
/// (or `~/.config/fiches/tui.json`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TuiPrefs {
    pub theme: ThemeId,
    pub language: LanguageChoice,
}

impl Default for TuiPrefs {
    fn default() -> Self {
        Self {
            theme: ThemeId::TokyoNight,
            language: LanguageChoice::Auto,
        }
    }
}

pub fn default_prefs_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("fiches/tui.json"));
    }
    home::home_dir().map(|h| h.join(".config/fiches/tui.json"))
}

pub fn load_prefs(path: &Path) -> TuiPrefs {
    let Ok(raw) = fs::read_to_string(path) else {
        return TuiPrefs::default();
    };
    parse_prefs(&raw)
}

pub fn save_prefs(path: &Path, prefs: &TuiPrefs) -> io::Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent)?;

    let body = json!({
        "theme": theme_to_str(prefs.theme),
        "language": language_to_str(prefs.language),
    });
    let serialized = serde_json::to_string_pretty(&body)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

    let tmp_name = format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("tui")
    );
    let tmp_path = parent.join(tmp_name);
    fs::write(&tmp_path, format!("{serialized}\n"))?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

fn parse_prefs(raw: &str) -> TuiPrefs {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return TuiPrefs::default();
    };
    let theme = match value.get("theme").and_then(Value::as_str) {
        Some("nord") => ThemeId::Nord,
        _ => ThemeId::TokyoNight,
    };
    let language = match value.get("language").and_then(Value::as_str) {
        Some("en") => LanguageChoice::English,
        Some("fr") => LanguageChoice::French,
        _ => LanguageChoice::Auto,
    };
    TuiPrefs { theme, language }
}

const fn theme_to_str(theme: ThemeId) -> &'static str {
    match theme {
        ThemeId::TokyoNight => "tokyo_night",
        ThemeId::Nord => "nord",
    }
}

const fn language_to_str(lang: LanguageChoice) -> &'static str {
    match lang {
        LanguageChoice::Auto => "auto",
        LanguageChoice::English => "en",
        LanguageChoice::French => "fr",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir()
            .join(format!("fiches-prefs-test-{nanos}"))
            .join("fiches/tui.json")
    }

    #[test]
    fn round_trips_prefs_and_falls_back_on_missing_or_invalid_json() {
        let path = unique_temp_path();
        assert_eq!(load_prefs(&path), TuiPrefs::default());

        let prefs = TuiPrefs {
            theme: ThemeId::Nord,
            language: LanguageChoice::French,
        };
        save_prefs(&path, &prefs).unwrap();
        assert_eq!(load_prefs(&path), prefs);

        fs::write(&path, "{not valid json").unwrap();
        assert_eq!(load_prefs(&path), TuiPrefs::default());

        if let Some(root) = path.parent().and_then(Path::parent) {
            let _ = fs::remove_dir_all(root);
        }
    }
}
