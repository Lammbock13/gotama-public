use crate::error::AppResult;
use crate::oauth::client_config::write_private;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Merker der Ersteinrichtung. Die Datei enthält nur Zeitstempel und eine
/// Versionsnummer, keine Zugangsdaten und keine Kontowerte.
pub const SETUP_MARKER_FILE: &str = "setup.json";

const MARKER_VERSION: u32 = 1;

/// Öffentlicher Zustand der Ersteinrichtung für die Oberfläche.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub completed: bool,
    /// „Später einrichten“ wurde gewählt. Der Assistent erscheint dann nicht
    /// erneut automatisch; nur der Weg in den Einstellungen öffnet ihn wieder.
    pub dismissed: bool,
    /// Nur beim ersten Start: Assistent automatisch zeigen, wenn noch nichts
    /// eingerichtet ist. Eine bestehende Verbindung wird nie unterbrochen.
    pub show_wizard: bool,
    pub completed_at: Option<u64>,
    pub configured: bool,
    pub connected: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct MarkerState {
    pub completed_at: Option<u64>,
    pub dismissed_at: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetupMarker {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    completed_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dismissed_at: Option<u64>,
    version: u32,
}

/// Liest den Merker. Eine fehlende oder beschädigte Datei gilt als
/// „noch nicht eingerichtet“.
pub fn read(path: &Path) -> MarkerState {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return MarkerState::default();
    };
    let Ok(marker) = serde_json::from_str::<SetupMarker>(&raw) else {
        return MarkerState::default();
    };

    if marker.version != MARKER_VERSION {
        return MarkerState::default();
    }

    MarkerState {
        completed_at: marker.completed_at.filter(|value| *value > 0),
        dismissed_at: marker.dismissed_at.filter(|value| *value > 0),
    }
}

/// Legt den Abschluss mit Rechten `0600` ab. Es wird nichts Geheimes geschrieben.
pub fn write_completed(path: &Path) -> AppResult<u64> {
    let completed_at = now_seconds();
    write_marker(
        path,
        &SetupMarker {
            completed_at: Some(completed_at),
            dismissed_at: None,
            version: MARKER_VERSION,
        },
    )?;
    Ok(completed_at)
}

/// Merkt „Später einrichten“ ohne Abschluss.
pub fn write_dismissed(path: &Path) -> AppResult<u64> {
    let dismissed_at = now_seconds();
    write_marker(
        path,
        &SetupMarker {
            completed_at: None,
            dismissed_at: Some(dismissed_at),
            version: MARKER_VERSION,
        },
    )?;
    Ok(dismissed_at)
}

fn write_marker(path: &Path, marker: &SetupMarker) -> AppResult<()> {
    let payload = serde_json::to_vec_pretty(marker)
        .map_err(|_| crate::error::ErrorDto::new("setup_status_not_saveable"))?;
    write_private(path, &payload)
}

/// Entfernt den Merker. Die Verbindung und die Client-Konfiguration bleiben.
pub fn remove_marker(path: &Path) -> AppResult<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(crate::error::ErrorDto::new("setup_status_reset_failed")),
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gotama-setup-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn marker_round_trips_without_values() {
        let dir = temp_dir("marker");
        let path = dir.join(SETUP_MARKER_FILE);

        assert!(read(&path).completed_at.is_none());
        let written = write_completed(&path).unwrap();
        assert!(written > 0);
        assert_eq!(read(&path).completed_at, Some(written));
        assert!(read(&path).dismissed_at.is_none());

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("completedAt"));
        assert!(!raw.contains("token"));
        assert!(!raw.contains("secret"));
        assert!(!raw.contains("dismissedAt"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        remove_marker(&path).unwrap();
        assert!(read(&path).completed_at.is_none());
        remove_marker(&path).unwrap();

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn dismiss_is_not_a_completion() {
        let dir = temp_dir("dismiss");
        let path = dir.join(SETUP_MARKER_FILE);

        let written = write_dismissed(&path).unwrap();
        assert!(written > 0);

        let state = read(&path);
        assert!(state.completed_at.is_none());
        assert_eq!(state.dismissed_at, Some(written));

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("dismissedAt"));
        assert!(!raw.contains("completedAt"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn broken_marker_counts_as_not_completed() {
        let dir = temp_dir("broken");
        let path = dir.join(SETUP_MARKER_FILE);
        std::fs::write(&path, "{").unwrap();
        assert!(read(&path).completed_at.is_none());

        std::fs::write(&path, r#"{"completedAt": 0, "version": 1}"#).unwrap();
        assert!(read(&path).completed_at.is_none());

        std::fs::write(&path, r#"{"completedAt": 123, "version": 99}"#).unwrap();
        assert!(read(&path).completed_at.is_none());

        std::fs::remove_dir_all(dir).ok();
    }
}
