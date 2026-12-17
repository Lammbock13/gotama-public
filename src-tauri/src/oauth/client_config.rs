use crate::error::{invalid_config, AppResult, ErrorDto};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const DEFAULT_AUTH_URI: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";

const ALLOWED_AUTH_HOST: &str = "accounts.google.com";
const ALLOWED_TOKEN_HOSTS: [&str; 2] = ["oauth2.googleapis.com", "www.googleapis.com"];

/// Werte, die das Build-Skript aus einer Datei außerhalb des Repositorys
/// erzeugt. Im Repository und in Debug-Builds stehen keine Werte.
mod product {
    include!(concat!(env!("OUT_DIR"), "/product_client.rs"));
}

/// Geprüfte Client-Konfiguration.
///
/// Das Client-Secret ist bei einem Public Client nicht vertraulich (ADR 0007).
/// Es wird nicht protokolliert und nicht an die Oberfläche gegeben.
#[derive(Clone)]
pub struct ClientConfig {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub project_id: Option<String>,
    pub auth_uri: String,
    pub token_uri: String,
}

impl std::fmt::Debug for ClientConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ClientConfig")
            .field("client_id", &self.client_id_hint())
            .field("client_secret", &self.client_secret.as_ref().map(|_| "[gesetzt]"))
            .field("project_id", &self.project_id)
            .field("auth_uri", &self.auth_uri)
            .field("token_uri", &self.token_uri)
            .finish()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredConfig {
    client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    client_secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project_id: Option<String>,
    auth_uri: String,
    token_uri: String,
}

impl ClientConfig {
    /// Client, der im Programm eingebaut ist. Er gehört zum Produkt, nicht zum
    /// Konto des Kunden: Der Kunde drückt nur auf „Mit Google anmelden“.
    pub fn product() -> Option<Self> {
        let client_id = product::PRODUCT_CLIENT_ID?.trim();
        if validate_client_id(client_id).is_err() {
            return None;
        }

        Some(Self {
            client_id: client_id.to_string(),
            client_secret: product::PRODUCT_CLIENT_SECRET
                .map(str::trim)
                .filter(|secret| !secret.is_empty())
                .map(str::to_string),
            project_id: None,
            auth_uri: DEFAULT_AUTH_URI.to_string(),
            token_uri: DEFAULT_TOKEN_URI.to_string(),
        })
    }

    /// Liest eine vorhandene Client-Datei. Sie hat Vorrang vor dem eingebauten
    /// Client und wird zum Beispiel für Tests mit einem lokalen Server genutzt.
    pub fn load(path: &Path) -> AppResult<Self> {
        let raw = fs::read_to_string(path).map_err(|_| invalid_config())?;
        let stored: StoredConfig = serde_json::from_str(&raw).map_err(|_| invalid_config())?;

        validate_client_id(&stored.client_id)?;
        let auth_uri = validate_auth_uri(&stored.auth_uri)?;
        let token_uri = validate_token_uri(&stored.token_uri)?;

        Ok(Self {
            client_id: stored.client_id,
            client_secret: stored
                .client_secret
                .map(|secret| secret.trim().to_string())
                .filter(|secret| !secret.is_empty()),
            project_id: stored
                .project_id
                .map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty()),
            auth_uri,
            token_uri,
        })
    }

    /// Schreibt die Konfiguration mit den Rechten `0600`. Wird im Betrieb nicht
    /// gebraucht; nur Tests legen damit eine eigene Datei an.
    #[cfg(test)]
    pub fn store(&self, path: &Path) -> AppResult<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|_| ErrorDto::new("config_dir_not_writable"))?;
        }

        let stored = StoredConfig {
            client_id: self.client_id.clone(),
            client_secret: self.client_secret.clone(),
            project_id: self.project_id.clone(),
            auth_uri: self.auth_uri.clone(),
            token_uri: self.token_uri.clone(),
        };

        let payload = serde_json::to_vec_pretty(&stored)
            .map_err(|_| ErrorDto::new("config_not_saveable"))?;

        write_private(path, &payload)
    }

    pub fn client_id_hint(&self) -> String {
        let visible: String = self.client_id.chars().take(12).collect();
        format!("{visible}…")
    }
}

/// Schreibt eine Datei mit `0600` (Unix) und ersetzt vorhandene Inhalte.
pub fn write_private(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options
        .open(path)
        .map_err(|_| ErrorDto::new("file_not_writable"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    file.write_all(bytes)
        .map_err(|_| ErrorDto::new("file_not_writable"))?;
    file.flush()
        .map_err(|_| ErrorDto::new("file_not_writable"))?;

    Ok(())
}

fn validate_client_id(client_id: &str) -> AppResult<()> {
    if client_id.len() < 30 || client_id.len() > 200 {
        return Err(invalid_config());
    }
    if !client_id.ends_with(".apps.googleusercontent.com") {
        return Err(invalid_config());
    }
    if client_id.contains(char::is_whitespace) {
        return Err(invalid_config());
    }
    Ok(())
}

fn validate_auth_uri(uri: &str) -> AppResult<String> {
    let parsed = url::Url::parse(uri).map_err(|_| invalid_config())?;
    let host_ok = parsed.host_str() == Some(ALLOWED_AUTH_HOST);
    if parsed.scheme() != "https" || !host_ok {
        return Err(invalid_config());
    }
    Ok(uri.to_string())
}

fn validate_token_uri(uri: &str) -> AppResult<String> {
    let parsed = url::Url::parse(uri).map_err(|_| invalid_config())?;

    // Nur im Test-Build: der lokale Mock-Server spricht HTTP auf 127.0.0.1.
    // Im Release-Build existiert diese Ausnahme nicht.
    if is_test_loopback(&parsed) {
        if parsed.path().ends_with("/token") {
            return Ok(uri.to_string());
        }
        return Err(invalid_config());
    }

    let host_ok = parsed
        .host_str()
        .map(|host| ALLOWED_TOKEN_HOSTS.contains(&host))
        .unwrap_or(false);

    if parsed.scheme() != "https" || !host_ok || !parsed.path().ends_with("/token") {
        return Err(invalid_config());
    }
    Ok(uri.to_string())
}

#[cfg(test)]
fn is_test_loopback(parsed: &url::Url) -> bool {
    parsed.scheme() == "http" && parsed.host_str() == Some("127.0.0.1")
}

#[cfg(not(test))]
fn is_test_loopback(_parsed: &url::Url) -> bool {
    false
}

/// Leitet den Widerrufs-Endpunkt aus der Token-Adresse ab: gleiche Herkunft,
/// Pfad `/revoke`.
pub fn revoke_uri_for(token_uri: &str) -> AppResult<String> {
    let mut parsed = url::Url::parse(token_uri).map_err(|_| invalid_config())?;
    if parsed.host_str().is_none() {
        return Err(invalid_config());
    }
    parsed.set_path("/revoke");
    parsed.set_query(None);
    parsed.set_fragment(None);
    Ok(parsed.to_string())
}

pub fn default_config_path(config_dir: &Path) -> PathBuf {
    config_dir.join("oauth-client.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gotama-test-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample() -> ClientConfig {
        ClientConfig {
            client_id: "123456789012-test.apps.googleusercontent.com".to_string(),
            client_secret: Some("test-secret-value".to_string()),
            project_id: Some("test-project".to_string()),
            auth_uri: DEFAULT_AUTH_URI.to_string(),
            token_uri: DEFAULT_TOKEN_URI.to_string(),
        }
    }

    #[test]
    fn client_id_validation_accepts_only_google_ids() {
        assert!(validate_client_id("123456789012-test.apps.googleusercontent.com").is_ok());
        assert!(validate_client_id("123456789012-test").is_err());
        assert!(validate_client_id("x.apps.googleusercontent.com").is_err());
        assert!(validate_client_id("123456789012 test.apps.googleusercontent.com").is_err());
    }

    #[test]
    fn stored_config_round_trips_with_owner_only_permissions() {
        let dir = temp_dir("config");
        let path = dir.join("oauth-client.json");
        let config = sample();

        config.store(&path).unwrap();
        let loaded = ClientConfig::load(&path).unwrap();

        assert_eq!(loaded.client_id, config.client_id);
        assert_eq!(loaded.client_secret, config.client_secret);
        assert_eq!(loaded.project_id, config.project_id);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("redirect_uris"));
        assert!(raw.contains("clientId"));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_rejects_foreign_hosts_and_broken_files() {
        let dir = temp_dir("config-bad");
        let path = dir.join("oauth-client.json");
        let foreign_host = ["example", "invalid"].join(".");

        fs::write(&path, "{").unwrap();
        assert!(ClientConfig::load(&path).is_err());

        let mut config = sample();
        config.token_uri = format!("https://{foreign_host}/token");
        config.store(&path).unwrap();
        assert!(ClientConfig::load(&path).is_err());

        let mut config = sample();
        config.auth_uri = format!("https://{foreign_host}/auth");
        config.store(&path).unwrap();
        assert!(ClientConfig::load(&path).is_err());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn revoke_uri_matches_token_host() {
        assert_eq!(
            revoke_uri_for(DEFAULT_TOKEN_URI).unwrap(),
            "https://oauth2.googleapis.com/revoke"
        );
    }

    #[test]
    fn debug_output_does_not_reveal_secret() {
        let debug = format!("{:?}", sample());

        assert!(!debug.contains("test-secret-value"));
        assert!(debug.contains("[gesetzt]"));
    }

    #[test]
    fn rewrite_replaces_content_and_restricts_existing_file() {
        let dir = temp_dir("config-rewrite");
        let path = dir.join("oauth-client.json");
        fs::write(&path, "alter-inhalt").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        }

        sample().store(&path).unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("clientId"));
        assert!(!raw.contains("alter-inhalt"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_rejects_insecure_endpoints() {
        let dir = temp_dir("config-endpoints");
        let path = dir.join("oauth-client.json");

        let mut config = sample();
        config.token_uri = "http://oauth2.googleapis.com/token".to_string();
        config.store(&path).unwrap();
        assert!(ClientConfig::load(&path).is_err());

        let mut config = sample();
        config.token_uri = "https://oauth2.googleapis.com/not-token".to_string();
        config.store(&path).unwrap();
        assert!(ClientConfig::load(&path).is_err());

        let mut config = sample();
        config.auth_uri = "http://accounts.google.com/o/oauth2/v2/auth".to_string();
        config.store(&path).unwrap();
        assert!(ClientConfig::load(&path).is_err());

        fs::remove_dir_all(&dir).ok();
    }
}
