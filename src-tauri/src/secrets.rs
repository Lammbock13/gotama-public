use crate::error::{storage_unavailable, AppResult, ErrorDto};
use crate::oauth::client_config::write_private;
use serde::Serialize;
use std::path::PathBuf;

/// Dienstname im Betriebssystem-Schlüsselspeicher (ADR 0007).
pub const SERVICE: &str = "app.personalgoogledashboard.desktop";

/// Kennung des ersten Profils. bleibt für bestehende Installationen und
/// Testwerkzeuge stabil; weitere Profile bekommen eigene Kennungen.
pub const ACCOUNT_KEY: &str = "primary";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecureStorageStatus {
    pub available: bool,
    pub backend: String,
    pub message_code: String,
}

/// Ablage für Refresh-Tokens. Jedes Profil hat einen eigenen Eintrag unter
/// seiner Kennung. Ein Klartext-Rückfall existiert nicht.
pub trait TokenStore: Send + Sync {
    fn is_available(&self) -> bool;
    fn store(&self, key: &str, token: &str) -> AppResult<()>;
    fn load(&self, key: &str) -> AppResult<Option<String>>;
    fn delete(&self, key: &str) -> AppResult<()>;
}

/// Verschlüsselung für die Token-Ablage. Auf Android hält der Android Keystore
/// den Schlüssel; auf dem Desktop und in Tests wird nur der Dateiteil genutzt.
pub trait TokenCipher: Send + Sync {
    fn is_available(&self) -> bool;
    fn encrypt(&self, plaintext: &[u8]) -> AppResult<Vec<u8>>;
    fn decrypt(&self, ciphertext: &[u8]) -> AppResult<Vec<u8>>;
}

/// Verschlüsselte Token-Ablage in der privaten App-Ablage. Auf der Platte
/// steht nur der Chiffretext; er ist an den Schlüssel des Geräts gebunden.
pub struct EncryptedFileStore<C: TokenCipher> {
    dir: PathBuf,
    cipher: C,
}

impl<C: TokenCipher> EncryptedFileStore<C> {
    pub fn new(dir: PathBuf, cipher: C) -> Self {
        Self { dir, cipher }
    }

    fn path_for(&self, key: &str) -> PathBuf {
        let mut name = String::from("token-");
        for byte in key.as_bytes() {
            name.push_str(&format!("{byte:02x}"));
        }
        name.push_str(".enc");
        self.dir.join(name)
    }
}

impl<C: TokenCipher> TokenStore for EncryptedFileStore<C> {
    fn is_available(&self) -> bool {
        self.cipher.is_available()
    }

    fn store(&self, key: &str, token: &str) -> AppResult<()> {
        if !self.cipher.is_available() {
            return Err(storage_unavailable());
        }
        std::fs::create_dir_all(&self.dir).map_err(|_| ErrorDto::new("file_not_writable"))?;
        let blob = self.cipher.encrypt(token.as_bytes())?;
        write_private(&self.path_for(key), &blob)
    }

    fn load(&self, key: &str) -> AppResult<Option<String>> {
        let path = self.path_for(key);
        let blob = match std::fs::read(&path) {
            Ok(blob) => blob,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Ok(None),
        };

        // Fehlt der Schlüssel oder ist der Inhalt ungültig, ist der Eintrag
        // nicht mehr nutzbar. Er wird entfernt; der Nutzer meldet sich neu an.
        match self.cipher.decrypt(&blob) {
            Ok(plain) => match String::from_utf8(plain) {
                Ok(token) => Ok(Some(token)),
                Err(_) => {
                    let _ = std::fs::remove_file(&path);
                    Ok(None)
                }
            },
            Err(_) => {
                let _ = std::fs::remove_file(&path);
                Ok(None)
            }
        }
    }

    fn delete(&self, key: &str) -> AppResult<()> {
        match std::fs::remove_file(self.path_for(key)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ErrorDto::new("file_not_writable")),
        }
    }
}

#[cfg(target_os = "linux")]
const BACKEND_CODE: &str = "system";
#[cfg(target_os = "windows")]
const BACKEND_CODE: &str = "windows";
#[cfg(target_os = "macos")]
const BACKEND_CODE: &str = "macos";
#[cfg(target_os = "android")]
const BACKEND_CODE: &str = "system";
#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "android"
)))]
const BACKEND_CODE: &str = "unsupported";

/// Desktop: Schlüsselspeicher des Betriebssystems über die `keyring`-Crate.
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub struct KeyringStore {
    service: String,
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
impl KeyringStore {
    pub fn new() -> Self {
        Self {
            service: SERVICE.to_string(),
        }
    }

    /// Auf dem Desktop bleibt der Systemschlüsselspeicher; der Pfad wird nicht
    /// gebraucht. Die Signatur ist für alle Plattformen gleich.
    pub fn with_dir(_dir: PathBuf) -> Self {
        Self::new()
    }

    #[cfg(test)]
    pub fn with_names(service: &str, _account: &str) -> Self {
        Self {
            service: service.to_string(),
        }
    }

    fn entry(&self, key: &str) -> AppResult<keyring::Entry> {
        keyring::Entry::new(&self.service, key).map_err(map_keyring_error)
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
impl Default for KeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
impl TokenStore for KeyringStore {
    fn is_available(&self) -> bool {
        let Ok(entry) = self.entry(ACCOUNT_KEY) else {
            return false;
        };

        match entry.get_password() {
            Ok(_) | Err(keyring::Error::NoEntry) => true,
            Err(_) => false,
        }
    }

    fn store(&self, key: &str, token: &str) -> AppResult<()> {
        self.entry(key)?
            .set_password(token)
            .map_err(map_keyring_error)
    }

    fn load(&self, key: &str) -> AppResult<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn delete(&self, key: &str) -> AppResult<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_keyring_error(error)),
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
fn map_keyring_error(error: keyring::Error) -> ErrorDto {
    match error {
        keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
            storage_unavailable()
        }
        keyring::Error::NoEntry => ErrorDto::new("token_not_stored"),
        _ => ErrorDto::new("secure_storage_rejected"),
    }
}

/// Android: Schlüssel im Android Keystore, Chiffretext in der privaten Ablage.
#[cfg(target_os = "android")]
pub struct KeyringStore {
    store: EncryptedFileStore<crate::android_keystore::AndroidKeystoreCipher>,
}

#[cfg(target_os = "android")]
impl KeyringStore {
    pub fn with_dir(dir: PathBuf) -> Self {
        Self {
            store: EncryptedFileStore::new(
                dir,
                crate::android_keystore::AndroidKeystoreCipher,
            ),
        }
    }
}

#[cfg(target_os = "android")]
impl TokenStore for KeyringStore {
    fn is_available(&self) -> bool {
        self.store.is_available()
    }

    fn store(&self, key: &str, token: &str) -> AppResult<()> {
        self.store.store(key, token)
    }

    fn load(&self, key: &str) -> AppResult<Option<String>> {
        self.store.load(key)
    }

    fn delete(&self, key: &str) -> AppResult<()> {
        self.store.delete(key)
    }
}

/// iOS und weitere Plattformen bekommen später ihren Schlüsselspeicher
/// (Keychain). Bis dahin gilt die Anmeldung nur für die Sitzung; einen
/// Klartext-Rückfall gibt es nicht.
#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "android"
)))]
pub struct KeyringStore;

#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "android"
)))]
impl KeyringStore {
    pub fn new() -> Self {
        Self
    }

    pub fn with_dir(_dir: PathBuf) -> Self {
        Self
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "android"
)))]
impl TokenStore for KeyringStore {
    fn is_available(&self) -> bool {
        false
    }

    fn store(&self, _key: &str, _token: &str) -> AppResult<()> {
        Err(storage_unavailable())
    }

    fn load(&self, _key: &str) -> AppResult<Option<String>> {
        Ok(None)
    }

    fn delete(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }
}

/// Status für die Oberfläche. Der Aufruf liest nur, er schreibt nichts.
pub fn status() -> SecureStorageStatus {
    #[cfg(target_os = "android")]
    let available = <crate::android_keystore::AndroidKeystoreCipher as TokenCipher>::is_available(
        &crate::android_keystore::AndroidKeystoreCipher,
    );
    #[cfg(not(target_os = "android"))]
    let available = KeyringStore::new().is_available();

    SecureStorageStatus {
        available,
        backend: BACKEND_CODE.to_string(),
        message_code: if available {
            "available".to_string()
        } else {
            "unavailable".to_string()
        },
    }
}

/// Ablage nur im Arbeitsspeicher. Sie wird ausschließlich in Tests verwendet,
/// damit kein Test in den echten Schlüsselspeicher schreibt.
#[cfg(test)]
pub struct MemoryStore {
    values: std::sync::Mutex<std::collections::HashMap<String, String>>,
    available: bool,
}

#[cfg(test)]
impl MemoryStore {
    pub fn available() -> Self {
        Self {
            values: std::sync::Mutex::new(std::collections::HashMap::new()),
            available: true,
        }
    }

    pub fn unavailable() -> Self {
        Self {
            values: std::sync::Mutex::new(std::collections::HashMap::new()),
            available: false,
        }
    }
}

#[cfg(test)]
impl TokenStore for MemoryStore {
    fn is_available(&self) -> bool {
        self.available
    }

    fn store(&self, key: &str, token: &str) -> AppResult<()> {
        if !self.available {
            return Err(storage_unavailable());
        }
        self.values
            .lock()
            .unwrap()
            .insert(key.to_string(), token.to_string());
        Ok(())
    }

    fn load(&self, key: &str) -> AppResult<Option<String>> {
        Ok(self.values.lock().unwrap().get(key).cloned())
    }

    fn delete(&self, key: &str) -> AppResult<()> {
        self.values.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trips() {
        let store = MemoryStore::available();

        assert!(store.is_available());
        assert_eq!(store.load("primary").unwrap(), None);
        store.store("primary", "token-value").unwrap();
        assert_eq!(store.load("primary").unwrap().as_deref(), Some("token-value"));
        store.store("second", "other-value").unwrap();
        assert_eq!(store.load("secondary-wrong").unwrap(), None);
        assert_eq!(store.load("second").unwrap().as_deref(), Some("other-value"));
        store.delete("primary").unwrap();
        assert_eq!(store.load("primary").unwrap(), None);
        assert_eq!(store.load("second").unwrap().as_deref(), Some("other-value"));
        store.delete("primary").unwrap();
    }

    #[test]
    fn unavailable_store_refuses_to_write() {
        let store = MemoryStore::unavailable();

        assert!(!store.is_available());
        let error = store.store("primary", "token-value").unwrap_err();
        assert!(error.is("storage_unavailable"));
        assert_eq!(store.load("primary").unwrap(), None);
    }

    #[test]
    fn status_never_claims_storage_without_backend() {
        let status = status();

        assert!(!status.backend.is_empty());
        if status.available {
            assert_eq!(status.message_code, "available");
        } else {
            assert_eq!(status.message_code, "unavailable");
        }
    }

    /// Prüft den echten Systemschlüsselspeicher. Nur ausführen, wenn eine
    /// entsperrte Sitzung mit Secret Service vorhanden ist:
    /// `cargo test -- --ignored keyring_round_trip`.
    #[test]
    #[ignore = "braucht einen entsperrten Systemschlüsselspeicher"]
    fn keyring_round_trip() {
        let store = KeyringStore::with_names(
            "app.personalgoogledashboard.desktop.test",
            "keyring-test-entry",
        );

        assert!(store.is_available());
        store.store("keyring-test-entry", "probe-value").unwrap();
        assert_eq!(
            store.load("keyring-test-entry").unwrap().as_deref(),
            Some("probe-value")
        );
        store.delete("keyring-test-entry").unwrap();
        assert_eq!(store.load("keyring-test-entry").unwrap(), None);
    }

    mod encrypted_store_tests {
        use super::*;
        use aes_gcm::aead::{Aead, KeyInit};
        use aes_gcm::{Aes256Gcm, Nonce};
        use std::path::Path;
        use std::time::{SystemTime, UNIX_EPOCH};

        /// AES-GCM mit festem Schlüssel im Speicher. Auf dem Gerät hält der
        /// Android Keystore den Schlüssel; die Datei-Logik ist dieselbe.
        struct TestCipher {
            key: [u8; 32],
            available: bool,
        }

        impl TestCipher {
            fn with_key(seed: u8) -> Self {
                Self {
                    key: [seed; 32],
                    available: true,
                }
            }

            fn unavailable() -> Self {
                Self {
                    key: [9; 32],
                    available: false,
                }
            }

            fn cipher(&self) -> Aes256Gcm {
                Aes256Gcm::new_from_slice(&self.key).unwrap()
            }
        }

        impl TokenCipher for TestCipher {
            fn is_available(&self) -> bool {
                self.available
            }

            fn encrypt(&self, plaintext: &[u8]) -> AppResult<Vec<u8>> {
                let mut nonce = [0u8; 12];
                getrandom::fill(&mut nonce).map_err(|_| ErrorDto::new("internal"))?;
                let ciphertext = self
                    .cipher()
                    .encrypt(Nonce::from_slice(&nonce), plaintext)
                    .map_err(|_| ErrorDto::new("secure_storage_rejected"))?;
                let mut blob = Vec::with_capacity(2 + nonce.len() + ciphertext.len());
                blob.push(1);
                blob.push(nonce.len() as u8);
                blob.extend_from_slice(&nonce);
                blob.extend_from_slice(&ciphertext);
                Ok(blob)
            }

            fn decrypt(&self, blob: &[u8]) -> AppResult<Vec<u8>> {
                if blob.len() < 15 || blob[0] != 1 || blob[1] != 12 {
                    return Err(ErrorDto::new("secure_storage_rejected"));
                }
                self.cipher()
                    .decrypt(Nonce::from_slice(&blob[2..14]), &blob[14..])
                    .map_err(|_| ErrorDto::new("secure_storage_rejected"))
            }
        }

        fn temp_store_dir(name: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!(
                "gotama-encrypted-{name}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn store_with(dir: &Path, seed: u8) -> EncryptedFileStore<TestCipher> {
            EncryptedFileStore::new(dir.to_path_buf(), TestCipher::with_key(seed))
        }

        #[test]
        fn encrypted_store_round_trips_and_never_writes_plaintext() {
            let dir = temp_store_dir("roundtrip");
            let store = store_with(&dir, 7);
            let token = "refresh-geheim-token-123";

            assert!(store.is_available());
            assert_eq!(store.load("primary").unwrap(), None);
            store.store("primary", token).unwrap();

            let path = store.path_for("primary");
            assert!(path.exists());
            let raw = std::fs::read(&path).unwrap();
            assert!(!raw.windows(token.len()).any(|window| window == token.as_bytes()));
            assert!(!raw.windows(6).any(|window| window == b"geheim"));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o600);
            }

            // Neustart: neuer Store mit demselben Schlüssel liest das Token.
            let restarted = store_with(&dir, 7);
            assert_eq!(restarted.load("primary").unwrap().as_deref(), Some(token));

            // Zweites Profil getrennt; Abmelden entfernt nur den aktiven Eintrag.
            restarted.store("p-zwei", "refresh-zwei").unwrap();
            assert_eq!(restarted.load("p-zwei").unwrap().as_deref(), Some("refresh-zwei"));
            restarted.delete("primary").unwrap();
            assert_eq!(restarted.load("primary").unwrap(), None);
            assert_eq!(restarted.load("p-zwei").unwrap().as_deref(), Some("refresh-zwei"));
            restarted.delete("primary").unwrap();

            // Erneutes Speichern nach Token-Erneuerung überschreibt den Eintrag.
            restarted.store("p-zwei", "refresh-neu").unwrap();
            assert_eq!(restarted.load("p-zwei").unwrap().as_deref(), Some("refresh-neu"));

            std::fs::remove_dir_all(dir).ok();
        }

        #[test]
        fn missing_or_wrong_key_allows_new_login() {
            let dir = temp_store_dir("wrongkey");
            let store = store_with(&dir, 1);
            store.store("primary", "refresh-alt").unwrap();

            // Anderer Schlüssel (z. B. Schlüssel fehlt im Keystore): Eintrag
            // wird entfernt und liefert kein Token. Danach ist Neuanmeldung möglich.
            let other_key = store_with(&dir, 2);
            assert_eq!(other_key.load("primary").unwrap(), None);
            assert!(!store.path_for("primary").exists());
            other_key.store("primary", "refresh-neu").unwrap();
            assert_eq!(
                other_key.load("primary").unwrap().as_deref(),
                Some("refresh-neu")
            );

            // Beschädigter Chiffretext gilt ebenfalls als nicht angemeldet.
            let path = store.path_for("primary");
            let mut raw = std::fs::read(&path).unwrap();
            let last = raw.len() - 1;
            raw[last] ^= 0xff;
            std::fs::write(&path, raw).unwrap();
            assert_eq!(other_key.load("primary").unwrap(), None);
            assert!(!path.exists());

            std::fs::remove_dir_all(dir).ok();
        }

        #[test]
        fn unavailable_cipher_refuses_write() {
            let dir = temp_store_dir("unavailable");
            let store = EncryptedFileStore::new(dir.clone(), TestCipher::unavailable());

            assert!(!store.is_available());
            let error = store.store("primary", "refresh-token").unwrap_err();
            assert!(error.is("storage_unavailable"));
            assert_eq!(store.load("primary").unwrap(), None);
            assert!(!store.path_for("primary").exists());

            std::fs::remove_dir_all(dir).ok();
        }

        #[test]
        fn file_names_stay_inside_the_app_directory() {
            let dir = temp_store_dir("names");
            let store = store_with(&dir, 4);
            store.store("../../outside", "refresh-token").unwrap();

            let path = store.path_for("../../outside");
            assert_eq!(path.parent(), Some(dir.as_path()));
            assert!(path.file_name().unwrap().to_string_lossy().starts_with("token-"));
            assert_eq!(
                store.load("../../outside").unwrap().as_deref(),
                Some("refresh-token")
            );

            std::fs::remove_dir_all(dir).ok();
        }
    }
}
