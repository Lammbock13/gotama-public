use crate::error::{AppResult, ErrorDto};
use crate::oauth::client_config::write_private;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const PREFERENCES_FILE: &str = "preferences.json";
const PREFERENCES_VERSION: u32 = 1;

const SCALES: [&str; 4] = ["compact", "standard", "large", "xlarge"];
const LANGUAGES: [&str; 15] = [
    "de", "en", "fr", "es", "it", "pt", "nl", "pl", "sv", "da", "no", "fi", "cs", "el", "tr",
];
const APPEARANCES: [&str; 4] = ["standard", "dark", "light", "custom"];
const DEFAULT_APPEARANCE: &str = "standard";
const DEFAULT_ACCENT: &str = "#aec8aa";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    pub ui_scale: String,
    pub language: Option<String>,
    pub appearance: String,
    pub accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreferencesFile {
    #[serde(default = "default_scale")]
    ui_scale: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default = "default_appearance")]
    appearance: String,
    #[serde(default = "default_accent")]
    accent: String,
    #[serde(default)]
    version: u32,
}

fn default_scale() -> String {
    "standard".to_string()
}

fn default_appearance() -> String {
    DEFAULT_APPEARANCE.to_string()
}

fn default_accent() -> String {
    DEFAULT_ACCENT.to_string()
}

impl PreferencesFile {
    fn defaults() -> Self {
        Self {
            ui_scale: default_scale(),
            language: None,
            appearance: default_appearance(),
            accent: default_accent(),
            version: PREFERENCES_VERSION,
        }
    }
}

fn public_preferences(file: &PreferencesFile) -> UiPreferences {
    UiPreferences {
        ui_scale: file.ui_scale.clone(),
        language: file.language.clone(),
        appearance: file.appearance.clone(),
        accent: file.accent.clone(),
    }
}

pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            path: config_dir.join(PREFERENCES_FILE),
        }
    }

    fn read(&self) -> PreferencesFile {
        let raw = std::fs::read_to_string(&self.path).ok();
        let parsed = raw
            .and_then(|text| serde_json::from_str::<PreferencesFile>(&text).ok())
            .filter(|file| {
                file.version == PREFERENCES_VERSION
                    && valid_scale(&file.ui_scale)
                    && valid_appearance(&file.appearance)
                    && normalize_accent(&file.accent).is_some()
            });

        match parsed {
            Some(file) => PreferencesFile {
                ui_scale: file.ui_scale,
                language: file.language.filter(|value| valid_language(value)),
                appearance: file.appearance,
                accent: normalize_accent(&file.accent).unwrap_or_else(default_accent),
                version: PREFERENCES_VERSION,
            },
            None => PreferencesFile::defaults(),
        }
    }

    pub fn load(&self) -> UiPreferences {
        public_preferences(&self.read())
    }

    pub fn set_scale(&self, scale: &str) -> AppResult<UiPreferences> {
        let scale = scale.trim();
        if !valid_scale(scale) {
            return Err(ErrorDto::new("invalid_scale"));
        }

        let current = self.read();
        let file = PreferencesFile {
            ui_scale: scale.to_string(),
            version: PREFERENCES_VERSION,
            ..current
        };
        self.write(&file)?;
        Ok(public_preferences(&file))
    }

    pub fn set_language(&self, language: &str) -> AppResult<UiPreferences> {
        let language = language.trim();
        if !valid_language(language) {
            return Err(ErrorDto::new("invalid_language"));
        }

        let current = self.read();
        let file = PreferencesFile {
            language: Some(language.to_string()),
            version: PREFERENCES_VERSION,
            ..current
        };
        self.write(&file)?;
        Ok(public_preferences(&file))
    }

    pub fn set_appearance(&self, appearance: &str) -> AppResult<UiPreferences> {
        let appearance = appearance.trim();
        if !valid_appearance(appearance) {
            return Err(ErrorDto::new("invalid_appearance"));
        }

        let current = self.read();
        let file = PreferencesFile {
            appearance: appearance.to_string(),
            version: PREFERENCES_VERSION,
            ..current
        };
        self.write(&file)?;
        Ok(public_preferences(&file))
    }

    pub fn set_accent(&self, accent: &str) -> AppResult<UiPreferences> {
        let accent =
            normalize_accent(accent).ok_or_else(|| ErrorDto::new("invalid_accent"))?;

        let current = self.read();
        let file = PreferencesFile {
            accent,
            version: PREFERENCES_VERSION,
            ..current
        };
        self.write(&file)?;
        Ok(public_preferences(&file))
    }

    fn write(&self, file: &PreferencesFile) -> AppResult<()> {
        let payload = serde_json::to_vec_pretty(file)
            .map_err(|_| ErrorDto::new("preference_not_saveable"))?;
        write_private(&self.path, &payload)
    }
}

fn valid_scale(value: &str) -> bool {
    SCALES.contains(&value)
}

fn valid_language(value: &str) -> bool {
    LANGUAGES.contains(&value)
}

fn valid_appearance(value: &str) -> bool {
    APPEARANCES.contains(&value)
}

/// Akzentfarbe als `#rrggbb` in Kleinbuchstaben; `#` darf auch fehlen.
fn normalize_accent(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", hex.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gotama-prefs-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_without_language_and_persists_scale() {
        let dir = temp_dir("scale");
        let store = PreferencesStore::new(dir.clone());

        let defaults = store.load();
        assert_eq!(defaults.ui_scale, "standard");
        assert_eq!(defaults.language, None);
        assert_eq!(defaults.appearance, "standard");
        assert_eq!(defaults.accent, "#aec8aa");

        let saved = store.set_scale("large").unwrap();
        assert_eq!(saved.ui_scale, "large");
        assert_eq!(saved.language, None);
        assert_eq!(saved.appearance, "standard");
        assert_eq!(saved.accent, "#aec8aa");
        assert_eq!(store.load().ui_scale, "large");

        let raw = std::fs::read_to_string(&store.path).unwrap();
        assert!(raw.contains("large"));
        assert!(!raw.contains("token"));

        let restarted = PreferencesStore::new(dir.clone());
        assert_eq!(restarted.load().ui_scale, "large");

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn persists_language_and_keeps_scale() {
        let dir = temp_dir("language");
        let store = PreferencesStore::new(dir.clone());
        store.set_scale("compact").unwrap();

        let saved = store.set_language("fr").unwrap();
        assert_eq!(saved.language.as_deref(), Some("fr"));
        assert_eq!(saved.ui_scale, "compact");

        let restarted = PreferencesStore::new(dir.clone());
        let loaded = restarted.load();
        assert_eq!(loaded.language.as_deref(), Some("fr"));
        assert_eq!(loaded.ui_scale, "compact");

        let raw = std::fs::read_to_string(&store.path).unwrap();
        assert!(raw.contains("\"language\": \"fr\""));

        // Ein späterer Skalierungswechsel entfernt die Sprache nicht.
        let changed = store.set_scale("xlarge").unwrap();
        assert_eq!(changed.language.as_deref(), Some("fr"));
        assert_eq!(store.load().language.as_deref(), Some("fr"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn persists_appearance_and_accent_across_restart() {
        let dir = temp_dir("appearance");
        let store = PreferencesStore::new(dir.clone());
        store.set_scale("large").unwrap();
        store.set_language("tr").unwrap();

        let appearance = store.set_appearance("custom").unwrap();
        assert_eq!(appearance.appearance, "custom");
        assert_eq!(appearance.accent, "#aec8aa");
        assert_eq!(appearance.ui_scale, "large");
        assert_eq!(appearance.language.as_deref(), Some("tr"));

        let accent = store.set_accent("1A2B3C").unwrap();
        assert_eq!(accent.appearance, "custom");
        assert_eq!(accent.accent, "#1a2b3c");
        assert_eq!(accent.ui_scale, "large");
        assert_eq!(accent.language.as_deref(), Some("tr"));

        let restarted = PreferencesStore::new(dir.clone());
        let loaded = restarted.load();
        assert_eq!(loaded.appearance, "custom");
        assert_eq!(loaded.accent, "#1a2b3c");
        assert_eq!(loaded.ui_scale, "large");
        assert_eq!(loaded.language.as_deref(), Some("tr"));

        // Weitere Wechsel erhalten Darstellung und Akzent.
        let light = store.set_appearance("light").unwrap();
        assert_eq!(light.accent, "#1a2b3c");
        assert_eq!(light.ui_scale, "large");
        let scaled = store.set_scale("compact").unwrap();
        assert_eq!(scaled.appearance, "light");
        assert_eq!(scaled.accent, "#1a2b3c");
        let language = store.set_language("en").unwrap();
        assert_eq!(language.appearance, "light");
        assert_eq!(language.accent, "#1a2b3c");
        assert_eq!(language.ui_scale, "compact");

        let raw = std::fs::read_to_string(&store.path).unwrap();
        assert!(raw.contains("\"appearance\": \"light\""));
        assert!(raw.contains("\"accent\": \"#1a2b3c\""));
        assert!(!raw.contains("token"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rejects_unknown_values_and_broken_files() {
        let dir = temp_dir("bad");
        let store = PreferencesStore::new(dir.clone());

        assert!(store.set_scale("riesig").is_err());
        assert!(store.set_language("xx").is_err());
        assert!(store.set_appearance("neon").is_err());
        assert!(store.set_accent("rot").is_err());
        assert!(store.set_accent("#12345").is_err());
        assert!(store.set_accent("#gggggg").is_err());
        let loaded = store.load();
        assert_eq!(loaded.ui_scale, "standard");
        assert_eq!(loaded.language, None);
        assert_eq!(loaded.appearance, "standard");
        assert_eq!(loaded.accent, "#aec8aa");

        // Eine alte Datei ohne die neuen Felder bleibt gültig.
        std::fs::write(
            &store.path,
            r#"{"uiScale":"large","language":"fr","version":1}"#,
        )
        .unwrap();
        let legacy = store.load();
        assert_eq!(legacy.ui_scale, "large");
        assert_eq!(legacy.language.as_deref(), Some("fr"));
        assert_eq!(legacy.appearance, "standard");
        assert_eq!(legacy.accent, "#aec8aa");

        // Gültige Werte bleiben bei einem abgelehnten Wechsel erhalten.
        store.set_appearance("dark").unwrap();
        store.set_accent("#AbCdEf").unwrap();
        assert!(store.set_appearance("neon").is_err());
        assert!(store.set_accent("nope").is_err());
        let kept = store.load();
        assert_eq!(kept.appearance, "dark");
        assert_eq!(kept.accent, "#abcdef");
        assert_eq!(kept.ui_scale, "large");
        assert_eq!(kept.language.as_deref(), Some("fr"));

        std::fs::write(&store.path, "{").unwrap();
        assert_eq!(store.load().ui_scale, "standard");
        assert_eq!(store.load().appearance, "standard");
        assert_eq!(store.load().accent, "#aec8aa");

        std::fs::write(&store.path, r#"{"uiScale":"riesig","version":1}"#).unwrap();
        assert_eq!(store.load().ui_scale, "standard");

        std::fs::write(
            &store.path,
            r#"{"uiScale":"standard","language":"xx","version":1}"#,
        )
        .unwrap();
        assert_eq!(store.load().language, None);

        std::fs::write(
            &store.path,
            r##"{"uiScale":"standard","appearance":"neon","accent":"#123456","version":1}"##,
        )
        .unwrap();
        let invalid_appearance = store.load();
        assert_eq!(invalid_appearance.appearance, "standard");
        assert_eq!(invalid_appearance.accent, "#aec8aa");

        std::fs::write(
            &store.path,
            r#"{"uiScale":"standard","appearance":"light","accent":"blue","version":1}"#,
        )
        .unwrap();
        let invalid_accent = store.load();
        assert_eq!(invalid_accent.appearance, "standard");
        assert_eq!(invalid_accent.accent, "#aec8aa");

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn preferences_file_is_owner_only_without_account_data() {
        let dir = temp_dir("private");
        let store = PreferencesStore::new(dir.clone());
        store.set_scale("large").unwrap();
        store.set_language("de").unwrap();
        store.set_appearance("custom").unwrap();
        store.set_accent("#123456").unwrap();

        let path = dir.join("preferences.json");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("token"));
        assert!(!raw.contains("secret"));
        assert!(!raw.contains("@"));
        assert!(raw.contains("\"appearance\": \"custom\""));
        assert!(raw.contains("\"accent\": \"#123456\""));

        std::fs::remove_dir_all(dir).ok();
    }
}
