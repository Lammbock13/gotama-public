//! Lokaler Cache für Google-Daten in SQLite.
//!
//! Die Datenbank wird beim ersten Start automatisch angelegt und liegt nur im
//! Anwendungsdatenverzeichnis des Nutzers. Alle Nutzdaten werden mit
//! AES-256-GCM verschlüsselt; der Schlüssel liegt im Systemschlüsselspeicher
//! (ADR 0011). Ohne Schlüsselspeicher bleibt der Cache aus; es gibt keinen
//! Klartext-Rückfall. Jedes Konto hat eigene Einträge.

use crate::error::AppResult;
use crate::secrets::TokenStore;
use crate::state::AppState;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CACHE_FILE: &str = "cache.sqlite3";
const CACHE_KEY_ENTRY: &str = "cache-key";

/// Ablaufzeit für Listen (Mail, Kalender, Tasks, Drive, Docs): 2 Minuten.
pub const TTL_LIST_SECS: u64 = 120;
/// Ablaufzeit für einzelne Inhalte (Mail, Dokument): 5 Minuten.
pub const TTL_DETAIL_SECS: u64 = 300;

/// Antwort mit Zwischenspeicher-Kennzeichen.
///
/// `from_cache` zeigt, dass die Daten aus der lokalen Datenbank kommen.
/// `stale` zeigt, dass sie älter als die Ablaufzeit sind und im Hintergrund
/// aktualisiert werden sollten.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cached<T> {
    pub data: T,
    pub from_cache: bool,
    pub stale: bool,
    pub updated_at: Option<u64>,
}

pub struct Cache {
    conn: Mutex<Connection>,
    store: Arc<dyn TokenStore>,
    key: Mutex<Option<[u8; 32]>>,
}

impl Cache {
    /// Öffnet oder erstellt die lokale Datenbank. Schlägt etwas fehl, bleibt
    /// der Cache aus und die App arbeitet ohne ihn weiter.
    pub fn open(dir: &Path, store: Arc<dyn TokenStore>) -> Option<Self> {
        let path = dir.join(CACHE_FILE);
        let conn = Connection::open(&path).ok()?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS cache_entries (
               profile_id TEXT NOT NULL,
               kind TEXT NOT NULL,
               cache_key TEXT NOT NULL,
               payload TEXT NOT NULL,
               updated_at INTEGER NOT NULL,
               PRIMARY KEY (profile_id, kind, cache_key)
             );
             CREATE INDEX IF NOT EXISTS idx_cache_kind
               ON cache_entries(profile_id, kind);",
        )
        .ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Some(Self {
            conn: Mutex::new(conn),
            store,
            key: Mutex::new(None),
        })
    }

    fn key(&self) -> Option<[u8; 32]> {
        if let Ok(guard) = self.key.lock() {
            if let Some(key) = *guard {
                return Some(key);
            }
        }
        if !self.store.is_available() {
            return None;
        }
        let stored = self.store.load(CACHE_KEY_ENTRY).ok().flatten();
        let key = match stored.as_deref().and_then(decode_key) {
            Some(key) => key,
            None => {
                let mut raw = [0u8; 32];
                getrandom::fill(&mut raw).ok()?;
                let encoded = base64::engine::general_purpose::STANDARD.encode(raw);
                if self.store.store(CACHE_KEY_ENTRY, &encoded).is_err() {
                    return None;
                }
                raw
            }
        };
        if let Ok(mut guard) = self.key.lock() {
            *guard = Some(key);
        }
        Some(key)
    }

    pub fn get(&self, profile_id: &str, kind: &str, cache_key: &str) -> Option<(String, u64)> {
        let row: Option<(String, i64)> = {
            let guard = self.conn.lock().ok()?;
            guard
                .query_row(
                    "SELECT payload, updated_at FROM cache_entries
                     WHERE profile_id = ?1 AND kind = ?2 AND cache_key = ?3",
                    params![profile_id, kind, cache_key],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .ok()?
        };
        let (payload, updated_at) = row?;
        let key = self.key()?;
        let plain = decrypt(&key, &payload)?;
        String::from_utf8(plain)
            .ok()
            .map(|json| (json, updated_at as u64))
    }

    pub fn put(&self, profile_id: &str, kind: &str, cache_key: &str, json: &str) {
        let Some(crypto_key) = self.key() else {
            return;
        };
        let Some(payload) = encrypt(&crypto_key, json.as_bytes()) else {
            return;
        };
        let now = now_seconds() as i64;
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "INSERT INTO cache_entries (profile_id, kind, cache_key, payload, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(profile_id, kind, cache_key)
                 DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
                params![profile_id, kind, cache_key, payload, now],
            );
        }
    }

    pub fn invalidate_kinds(&self, profile_id: &str, kinds: &[&str]) {
        if let Ok(guard) = self.conn.lock() {
            for kind in kinds {
                let _ = guard.execute(
                    "DELETE FROM cache_entries WHERE profile_id = ?1 AND kind = ?2",
                    params![profile_id, kind],
                );
            }
        }
    }

    pub fn clear_profile(&self, profile_id: &str) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "DELETE FROM cache_entries WHERE profile_id = ?1",
                params![profile_id],
            );
        }
    }

    #[cfg(test)]
    pub fn clear_all(&self) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute("DELETE FROM cache_entries", []);
        }
    }

    #[cfg(test)]
    pub fn backdate(&self, profile_id: &str, kind: &str, cache_key: &str, secs: u64) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "UPDATE cache_entries SET updated_at = updated_at - ?4
                 WHERE profile_id = ?1 AND kind = ?2 AND cache_key = ?3",
                params![profile_id, kind, cache_key, secs as i64],
            );
        }
    }
}

fn decode_key(value: &str) -> Option<[u8; 32]> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value.trim())
        .ok()?;
    if bytes.len() != 32 {
        return None;
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    Some(key)
}

fn encrypt(key: &[u8; 32], plain: &[u8]) -> Option<String> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).ok()?;
    let ciphertext = cipher.encrypt(Nonce::from_slice(&nonce), plain).ok()?;
    let mut out = Vec::with_capacity(12 + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Some(base64::engine::general_purpose::STANDARD.encode(out))
}

fn decrypt(key: &[u8; 32], payload: &str) -> Option<Vec<u8>> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .ok()?;
    if raw.len() < 13 {
        return None;
    }
    let (nonce, ciphertext) = raw.split_at(12);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher.decrypt(Nonce::from_slice(nonce), ciphertext).ok()
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Lädt eine Antwort aus dem Cache oder frisch von Google und speichert sie.
///
/// Mit `refresh = false` kommt vorhandene lokale Ware sofort zurück. Ist sie
/// älter als `ttl_secs`, steht `stale = true` in der Antwort, und die
/// Oberfläche lädt im Hintergrund frisch nach. Mit `refresh = true` wird immer
/// von Google geladen und der Cache aktualisiert.
pub async fn cached<T, F, Fut>(
    state: &AppState,
    kind: &str,
    cache_key: &str,
    ttl_secs: u64,
    refresh: bool,
    fetch: F,
) -> AppResult<Cached<T>>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = AppResult<T>>,
{
    if !refresh {
        if let Some((json, updated_at)) = state.cache_get(kind, cache_key) {
            if let Ok(data) = serde_json::from_str::<T>(&json) {
                let age = now_seconds().saturating_sub(updated_at);
                return Ok(Cached {
                    data,
                    from_cache: true,
                    stale: age > ttl_secs,
                    updated_at: Some(updated_at),
                });
            }
        }
    }

    let data = fetch().await?;
    let updated_at = now_seconds();
    if let Ok(json) = serde_json::to_string(&data) {
        state.cache_put(kind, cache_key, &json);
    }
    Ok(Cached {
        data,
        from_cache: false,
        stale: false,
        updated_at: Some(updated_at),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gotama-cache-{name}-{}-{}",
            std::process::id(),
            now_seconds()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn stores_and_reads_encrypted_values() {
        let dir = temp_dir("roundtrip");
        let store = Arc::new(MemoryStore::available());
        let cache = Cache::open(&dir, store.clone()).unwrap();

        cache.put("primary", "mail_list", "inbox", r#"{"ok":true}"#);
        let (json, updated) = cache.get("primary", "mail_list", "inbox").unwrap();
        assert_eq!(json, r#"{"ok":true}"#);
        assert!(updated > 0);

        // Auf der Platte steht kein Klartext.
        let raw = std::fs::read_to_string(dir.join(CACHE_FILE)).unwrap();
        assert!(!raw.contains("ok"));
        assert!(store.load(CACHE_KEY_ENTRY).unwrap().is_some());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn separates_profiles_and_invalidates_kinds() {
        let dir = temp_dir("profiles");
        let cache = Cache::open(&dir, Arc::new(MemoryStore::available())).unwrap();

        cache.put("primary", "tasks", "list=1", r#"["a"]"#);
        cache.put("second", "tasks", "list=1", r#"["b"]"#);
        assert_eq!(cache.get("primary", "tasks", "list=1").unwrap().0, r#"["a"]"#);
        assert_eq!(cache.get("second", "tasks", "list=1").unwrap().0, r#"["b"]"#);

        cache.invalidate_kinds("primary", &["tasks"]);
        assert!(cache.get("primary", "tasks", "list=1").is_none());
        assert!(cache.get("second", "tasks", "list=1").is_some());

        cache.clear_profile("second");
        assert!(cache.get("second", "tasks", "list=1").is_none());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn no_plaintext_fallback_without_keyring() {
        let dir = temp_dir("nokeyring");
        let cache = Cache::open(&dir, Arc::new(MemoryStore::unavailable())).unwrap();
        cache.put("primary", "mail_list", "inbox", r#"{"ok":true}"#);
        assert!(cache.get("primary", "mail_list", "inbox").is_none());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cached_answers_from_store_then_refreshes() {
        use crate::error::ErrorDto;
        use crate::oauth::flow::DEFAULT_TIMEOUT;
        use crate::secrets::{MemoryStore as Store, ACCOUNT_KEY};

        let dir = temp_dir("swr");
        let store = Arc::new(Store::available());
        let state = AppState::with_options(
            dir.clone(),
            store.clone(),
            "http://127.0.0.1:1".to_string(),
            DEFAULT_TIMEOUT,
        );
        store.store(ACCOUNT_KEY, "refresh").unwrap();

        // Leerer Cache: lädt frisch und speichert.
        let first: Cached<String> = futures::executor::block_on(cached(
            &state, "mail_list", "inbox", TTL_LIST_SECS, false,
            || async { Ok("eins".to_string()) },
        ))
        .unwrap();
        assert!(!first.from_cache);
        assert!(!first.stale);
        assert_eq!(first.data, "eins");

        // Vorhanden und frisch: Antwort kommt lokal, Abruf wird nicht gerufen.
        let second: Cached<String> = futures::executor::block_on(cached(
            &state, "mail_list", "inbox", TTL_LIST_SECS, false,
            || async { Err::<String, _>(ErrorDto::new("internal")) },
        ))
        .unwrap();
        assert!(second.from_cache);
        assert!(!second.stale);
        assert_eq!(second.data, "eins");

        // Abgelaufen: lokale Daten kommen sofort, Kennzeichen stale.
        state.cache_backdate("mail_list", "inbox", TTL_LIST_SECS + 1);
        let stale: Cached<String> = futures::executor::block_on(cached(
            &state, "mail_list", "inbox", TTL_LIST_SECS, false,
            || async { Err::<String, _>(ErrorDto::new("internal")) },
        ))
        .unwrap();
        assert!(stale.from_cache);
        assert!(stale.stale);
        assert_eq!(stale.data, "eins");

        // Aktualisieren holt frisch und überschreibt den Eintrag.
        let fresh: Cached<String> = futures::executor::block_on(cached(
            &state, "mail_list", "inbox", TTL_LIST_SECS, true,
            || async { Ok("zwei".to_string()) },
        ))
        .unwrap();
        assert!(!fresh.from_cache);
        assert_eq!(fresh.data, "zwei");
        let after: Cached<String> = futures::executor::block_on(cached(
            &state, "mail_list", "inbox", TTL_LIST_SECS, false,
            || async { Err::<String, _>(ErrorDto::new("internal")) },
        ))
        .unwrap();
        assert_eq!(after.data, "zwei");
        assert!(!after.stale);

        // Schreiben verwirft: nächster Abruf lädt neu.
        state.cache_invalidate(&["mail_list"]);
        let miss: Cached<String> = futures::executor::block_on(cached(
            &state, "mail_list", "inbox", TTL_LIST_SECS, false,
            || async { Ok("drei".to_string()) },
        ))
        .unwrap();
        assert!(!miss.from_cache);
        assert_eq!(miss.data, "drei");

        std::fs::remove_dir_all(dir).ok();
    }
}
