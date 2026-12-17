//! Selbsttest der Ersteinrichtung. Nur für `cargo test` übersetzt.
//!
//! Der Test nutzt ausschließlich erfundene Werte und lokale Mock-Server. Er
//! schreibt nie in die echte App-Konfiguration und nie in den echten
//! Schlüsselspeicher-Eintrag der Anwendung.
#![cfg(test)]

use crate::error::{AppResult, ErrorDto};
use crate::oauth::client_config::{ClientConfig, DEFAULT_AUTH_URI};
use crate::oauth::flow::{BrowserOpener, GMAIL_MODIFY_SCOPE, GOOGLE_SCOPES, TASKS_SCOPE};
use crate::secrets::{KeyringStore, MemoryStore, TokenStore, ACCOUNT_KEY};
use crate::state::AppState;
use crate::test_support::{MockResponse, MockServer};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::async_runtime::block_on;

const CLIENT_ID: &str = "123456789012-selftest.apps.googleusercontent.com";
const CLIENT_SECRET: &str = "selftest-secret-value";
const REFRESH_TOKEN: &str = "selftest-refresh-value";
const ACCESS_TOKEN: &str = "selftest-access-value";
const EMAIL: &str = "selftest@example.invalid";
const PROJECT_ID: &str = "selftest-project";

const SERVICE: &str = "app.personalgoogledashboard.desktop.selftest";
const ACCOUNT: &str = "wizard-selftest";

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Code,
    Denied,
    Silent,
}

/// Browser-Ersatz: ruft den Loopback-Callback selbst auf. Es öffnet sich kein
/// echtes Fenster und es wird kein echtes Google-Konto verwendet.
struct TestBrowser {
    answer: Answer,
    opened: Mutex<Option<String>>,
}

impl TestBrowser {
    fn new(answer: Answer) -> Self {
        Self {
            answer,
            opened: Mutex::new(None),
        }
    }

    fn opened(&self) -> bool {
        self.opened.lock().unwrap().is_some()
    }

    fn opened_url(&self) -> Option<String> {
        self.opened.lock().unwrap().clone()
    }
}

impl BrowserOpener for TestBrowser {
    fn open(&self, url: &str) -> AppResult<()> {
        *self.opened.lock().unwrap() = Some(url.to_string());

        if self.answer == Answer::Silent {
            return Ok(());
        }

        let parsed = url::Url::parse(url)
            .map_err(|_| ErrorDto::new("internal"))?;
        let mut redirect = String::new();
        let mut state = String::new();
        for (key, value) in parsed.query_pairs() {
            match key.as_ref() {
                "redirect_uri" => redirect = value.into_owned(),
                "state" => state = value.into_owned(),
                _ => {}
            }
        }

        let query = match self.answer {
            Answer::Code => format!("code=selftest-code&state={state}"),
            Answer::Denied => format!("error=access_denied&state={state}"),
            Answer::Silent => String::new(),
        };

        let target = url::Url::parse(&redirect)
            .map_err(|_| ErrorDto::new("internal"))?;

        std::thread::spawn(move || {
            if let Some(port) = target.port() {
                let path = format!("{}?{}", target.path(), query);
                let _ = crate::oauth::callback::send_test_request(port, &path);
            }
        });

        Ok(())
    }
}

struct Log {
    passed: usize,
    total: usize,
}

impl Log {
    fn new() -> Self {
        Self {
            passed: 0,
            total: 0,
        }
    }

    fn ok(&mut self, number: u32, title: &str, detail: &str) {
        self.passed += 1;
        self.total += 1;
        println!("SCHRITT {number:02} | {title:<40} | OK      | {detail}");
    }

    fn note(&mut self, number: u32, title: &str, detail: &str) {
        self.total += 1;
        println!("SCHRITT {number:02} | {title:<40} | HINWEIS | {detail}");
    }

    fn finish(&self) {
        println!(
            "ERGEBNIS: {} von {} Prüfungen bestanden.",
            self.passed, self.total
        );
    }
}

/// Aufräumen auch bei einem fehlgeschlagenen Test.
struct Sandbox {
    root: PathBuf,
    keyring_available: bool,
}

impl Sandbox {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "gotama-wizard-selftest-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();

        let probe = KeyringStore::with_names(SERVICE, ACCOUNT);
        let keyring_available = probe.is_available();
        let _ = probe.delete(ACCOUNT_KEY);

        Self {
            root,
            keyring_available,
        }
    }

    fn dir(&self, name: &str) -> PathBuf {
        let dir = self.root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn success_store(&self) -> Arc<dyn TokenStore> {
        if self.keyring_available {
            Arc::new(KeyringStore::with_names(SERVICE, ACCOUNT))
        } else {
            Arc::new(MemoryStore::available())
        }
    }

    /// Client-Datei mit Testwerten, deren Token-Adresse auf den lokalen Mock
    /// zeigt. Sie ersetzt im Test den eingebauten Client.
    fn client_file(&self, token_base: &str, state: &AppState) -> PathBuf {
        let path = state.config_path().to_path_buf();
        let config = ClientConfig {
            client_id: CLIENT_ID.to_string(),
            client_secret: Some(CLIENT_SECRET.to_string()),
            project_id: Some(PROJECT_ID.to_string()),
            auth_uri: DEFAULT_AUTH_URI.to_string(),
            token_uri: format!("{token_base}/token"),
        };
        config.store(&path).unwrap();
        path
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let store = KeyringStore::with_names(SERVICE, ACCOUNT);
        let _ = store.delete(ACCOUNT_KEY);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn state_for(dir: &Path, store: Arc<dyn TokenStore>, timeout: Duration) -> AppState {
    AppState::with_options(
        dir.to_path_buf(),
        store,
        "http://127.0.0.1:1".to_string(),
        timeout,
    )
}

fn state_with_google(
    dir: &Path,
    store: Arc<dyn TokenStore>,
    timeout: Duration,
    base: &str,
) -> AppState {
    AppState::with_options(dir.to_path_buf(), store, base.to_string(), timeout)
        .with_google_bases(base)
}

fn token_body() -> String {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
    let claims = format!(r#"{{"email":"{EMAIL}","email_verified":true,"aud":"{CLIENT_ID}"}}"#);
    let payload = URL_SAFE_NO_PAD.encode(claims.as_bytes());
    let id_token = format!("{header}.{payload}.signature");

    format!(
        r#"{{"token_type":"Bearer","access_token":"{ACCESS_TOKEN}","expires_in":3599,"refresh_token":"{REFRESH_TOKEN}","scope":"{GOOGLE_SCOPES}","id_token":"{id_token}"}}"#
    )
}

fn scan_for_values(root: &Path, values: &[&str]) -> usize {
    let mut hits = 0;
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(content) = std::fs::read(&path) else {
                continue;
            };
            if values
                .iter()
                .any(|value| content.windows(value.len()).any(|window| window == value.as_bytes()))
            {
                hits += 1;
            }
        }
    }

    hits
}

#[test]
fn wizard_end_to_end() {
    let started = Instant::now();
    let sandbox = Sandbox::new();
    let mut log = Log::new();

    // --- Schritt 1: frischer Zustand -------------------------------------
    let fresh_dir = sandbox.dir("fresh");
    let fresh = state_for(&fresh_dir, Arc::new(MemoryStore::available()), Duration::from_secs(2));
    let setup = fresh.setup_status();
    assert!(!setup.completed, "frischer Zustand gilt als abgeschlossen");
    assert!(setup.show_wizard, "Assistent wird im frischen Zustand nicht angeboten");
    assert!(!setup.configured && !setup.connected);
    log.ok(1, "Begrüßung und frischer Zustand", "Assistent wird genau einmal automatisch angeboten");

    // --- Schritt 2: Anmeldung ohne eigene Client-Datei -------------------
    match ClientConfig::product() {
        Some(product) => {
            let resolved = fresh.client_config().unwrap();
            assert_eq!(resolved.client_id, product.client_id);
            assert!(fresh.setup_status().configured);
            log.ok(
                2,
                "Anmeldung ohne eigene Client-Datei",
                "Client ist im Programm eingebaut",
            );
        }
        None => {
            let error = fresh.client_config().unwrap_err();
            assert!(error.is("not_configured"));
            let serialized = serde_json::to_string(&error).unwrap();
            assert!(!serialized.contains("JSON") && !serialized.contains("Client"));
            log.ok(
                2,
                "Anmeldung ohne eigene Client-Datei",
                "Debug-Bau: klare Meldung ohne Fachbegriffe",
            );
        }
    }

    // --- Schritt 3: Browser-Anmeldung mit Erfolg --------------------------
    let server = MockServer::start(vec![
        MockResponse::json(200, &token_body()),
        MockResponse::json(200, r#"{"emailAddress":"selftest@example.invalid"}"#),
        MockResponse::json(200, r#"{"items":[]}"#),
        MockResponse::json(200, r#"{"items":[]}"#),
        MockResponse::json(200, r#"{"files":[]}"#),
        MockResponse::json(
            404,
            r#"{"error":{"code":404,"status":"NOT_FOUND"}}"#,
        ),
    ]);
    let success_dir = sandbox.dir("success");
    let success = state_with_google(
        &success_dir,
        sandbox.success_store(),
        Duration::from_secs(3),
        &server.base_url(),
    );
    sandbox.client_file(&server.base_url(), &success);

    let browser = TestBrowser::new(Answer::Code);
    let status = block_on(success.connect(&browser)).unwrap();
    assert!(browser.opened());

    let auth_url = url::Url::parse(&browser.opened_url().unwrap()).unwrap();
    let requested = auth_url
        .query_pairs()
        .find_map(|(key, value)| (key == "scope").then(|| value.into_owned()))
        .unwrap_or_default();
    let requested: Vec<&str> = requested.split_whitespace().collect();
    assert!(requested.contains(&"openid"), "openid fehlt in der Autorisierung");
    assert!(requested.contains(&"email"), "email fehlt in der Autorisierung");
    assert!(!requested.contains(&"profile"), "profile wird nicht angefordert");

    assert!(status.connected);
    assert_eq!(status.account_email.as_deref(), Some(EMAIL));
    assert!(status.scopes.iter().any(|scope| scope == TASKS_SCOPE));
    assert!(
        status
            .scopes
            .iter()
            .any(|scope| scope == GMAIL_MODIFY_SCOPE),
        "Gmail-Recht fehlt im Status"
    );
    log.ok(3, "Anmeldung im Browser", "Callback angenommen, Verbindung hergestellt");

    // --- Schritt 4: Status ohne Tokens und Secrets ------------------------
    assert_eq!(success.status().account_email.as_deref(), Some(EMAIL));
    let visible = serde_json::to_string(&success.status()).unwrap();
    for secret in [ACCESS_TOKEN, REFRESH_TOKEN, CLIENT_SECRET] {
        assert!(!visible.contains(secret), "Oberfläche zeigt einen vertraulichen Wert");
    }
    // Das Client-Secret gehört in die lokale Client-Datei (0600). Tokens dürfen
    // dort nicht liegen; sie gehören ausschließlich in den Schlüsselspeicher.
    assert_eq!(scan_for_values(&success_dir, &[ACCESS_TOKEN, REFRESH_TOKEN]), 0);
    log.ok(4, "Status und Kontoadresse", "Adresse sichtbar, keine Tokens oder Secrets");

    // --- Schritt 5: Abbruch im Browser -----------------------------------
    let denied_server = MockServer::start(vec![]);
    let denied_dir = sandbox.dir("denied");
    let denied = state_for(
        &denied_dir,
        Arc::new(MemoryStore::available()),
        Duration::from_secs(3),
    );
    sandbox.client_file(&denied_server.base_url(), &denied);
    let error = block_on(denied.connect(&TestBrowser::new(Answer::Denied))).unwrap_err();
    assert!(error.is("consent_denied"), "Zustimmung: {}", error.code);
    assert!(!denied.status().connected);
    log.ok(5, "Abbruch im Browser", "Zustimmung verweigert, App bleibt bedienbar");

    // --- Schritt 6: keine Rückmeldung, Zeitlimit --------------------------
    let silent_dir = sandbox.dir("silent");
    let silent = state_for(
        &silent_dir,
        Arc::new(MemoryStore::available()),
        Duration::from_millis(400),
    );
    sandbox.client_file(&denied_server.base_url(), &silent);
    let started_timeout = Instant::now();
    let error = block_on(silent.connect(&TestBrowser::new(Answer::Silent))).unwrap_err();
    assert!(error.is("timeout"), "Zeitlimit: {}", error.code);
    assert!(started_timeout.elapsed() < Duration::from_secs(4));
    assert!(!silent.status().connected);
    log.ok(6, "Abbruch ohne Rückmeldung", "Zeitlimit greift, kein Hängen");

    // --- Schritt 7: Abbrechen aus der App --------------------------------
    let cancel_dir = sandbox.dir("cancel");
    let cancel = Arc::new(state_for(
        &cancel_dir,
        Arc::new(MemoryStore::available()),
        Duration::from_secs(5),
    ));
    sandbox.client_file(&denied_server.base_url(), &cancel);
    let trigger = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        trigger.cancel_connect();
    });
    let started_cancel = Instant::now();
    let error = block_on(cancel.connect(&TestBrowser::new(Answer::Silent))).unwrap_err();
    assert!(error.is("cancelled"), "Abbrechen: {}", error.code);
    assert!(started_cancel.elapsed() < Duration::from_secs(2));
    assert!(!cancel.status().connected);
    log.ok(7, "Abbrechen in der App", "Warten endet sofort, kein hängender Vorgang");

    // --- Schritt 8: falscher oder abgelaufener Code ----------------------
    let bad_server = MockServer::start(vec![MockResponse::json(
        400,
        r#"{"error":"invalid_grant"}"#,
    )]);
    let bad_dir = sandbox.dir("bad-code");
    let bad = state_for(
        &bad_dir,
        Arc::new(MemoryStore::available()),
        Duration::from_secs(3),
    );
    sandbox.client_file(&bad_server.base_url(), &bad);
    let error = block_on(bad.connect(&TestBrowser::new(Answer::Code))).unwrap_err();
    assert!(error.is("invalid_code"), "Code: {}", error.code);
    assert!(!bad.status().connected);
    log.ok(8, "Falscher oder abgelaufener Code", "klarer Fehlertext, erneut versuchbar");

    // --- Schritt 9: Abschluss und Neustart -------------------------------
    // Ohne erfolgreiche Dienstprüfung verweigert die App den Abschluss.
    let refused = success.complete_setup().unwrap_err();
    assert!(refused.is("services_unverified"));
    let checks = block_on(success.check_services()).unwrap();
    assert_eq!(checks.len(), 5);
    assert!(
        checks.iter().all(|check| check.ok),
        "Dienstprüfung: {checks:?}"
    );

    let finished = success.complete_setup().unwrap();
    assert!(finished.completed);
    assert!(!finished.show_wizard);
    assert!(finished.configured);
    assert!(success.config_path().exists());

    let stored = success.client_config().unwrap();
    assert_eq!(stored.client_id, CLIENT_ID, "Client-Datei wurde überschrieben");

    let restarted = state_for(
        &success_dir,
        sandbox.success_store(),
        Duration::from_secs(3),
    );
    let after_restart = restarted.setup_status();
    assert!(after_restart.completed);
    assert!(!after_restart.show_wizard);
    log.ok(9, "Abschluss und nächster Start", "Merker gesetzt, Assistent erscheint nicht erneut");

    // --- Schritt 12: Später einrichten ----------------------------------
    let skip_dir = sandbox.dir("skip");
    let skip = state_for(
        &skip_dir,
        Arc::new(MemoryStore::available()),
        Duration::from_secs(2),
    );
    assert!(skip.setup_status().show_wizard);
    let dismissed = skip.dismiss_setup().unwrap();
    assert!(!dismissed.completed);
    assert!(dismissed.dismissed);
    assert!(!dismissed.show_wizard);
    let skip_restart = state_for(
        &skip_dir,
        Arc::new(MemoryStore::available()),
        Duration::from_secs(2),
    );
    assert!(!skip_restart.setup_status().show_wizard);
    log.ok(10, "Später einrichten", "Assistent erscheint beim nächsten Start nicht erneut");

    // --- Schritt 13: Systemschlüsselspeicher -----------------------------
    if sandbox.keyring_available {
        let store = KeyringStore::with_names(SERVICE, ACCOUNT);
        assert_eq!(
            store.load(ACCOUNT_KEY).unwrap().as_deref(),
            Some(REFRESH_TOKEN),
            "Refresh-Token fehlt im Test-Eintrag des Schlüsselspeichers"
        );
        store.delete(ACCOUNT_KEY).unwrap();
        assert!(store.load(ACCOUNT_KEY).unwrap().is_none());
        log.ok(11, "Systemschlüsselspeicher", "Token gespeichert, gelesen und wieder entfernt");
    } else {
        log.note(11, "Systemschlüsselspeicher", "nicht verfügbar; Verbindung gilt nur für die Sitzung");
    }

    assert!(
        started.elapsed() < Duration::from_secs(60),
        "Selbsttest dauert zu lange"
    );

    log.finish();
    println!("DAUER: {:.1} s", started.elapsed().as_secs_f64());
}

#[test]
fn wizard_stops_when_a_service_is_disabled() {
    let dir = std::env::temp_dir().join(format!(
        "gotama-wizard-disabled-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let server = MockServer::start(vec![
        MockResponse::json(200, &token_body()),
        MockResponse::json(200, r#"{"emailAddress":"selftest@example.invalid"}"#),
        MockResponse::json(200, r#"{"items":[]}"#),
        MockResponse::json(200, r#"{"items":[]}"#),
        MockResponse::json(
            403,
            r#"{"error":{"code":403,"message":"Google Drive API has not been used in project 123 before or it is disabled.","status":"PERMISSION_DENIED","details":[{"reason":"SERVICE_DISABLED"}]}}"#,
        ),
        MockResponse::json(
            404,
            r#"{"error":{"code":404,"status":"NOT_FOUND"}}"#,
        ),
    ]);
    let state = state_with_google(
        &dir,
        Arc::new(MemoryStore::available()),
        Duration::from_secs(3),
        &server.base_url(),
    );
    ClientConfig {
        client_id: CLIENT_ID.to_string(),
        client_secret: Some(CLIENT_SECRET.to_string()),
        project_id: Some(PROJECT_ID.to_string()),
        auth_uri: DEFAULT_AUTH_URI.to_string(),
        token_uri: format!("{}/token", server.base_url()),
    }
    .store(state.config_path())
    .unwrap();

    let status = block_on(state.connect(&TestBrowser::new(Answer::Code))).unwrap();
    assert!(status.connected);
    assert!(state.complete_setup().unwrap_err().is("services_unverified"));

    let checks = block_on(state.check_services()).unwrap();
    let drive = checks
        .iter()
        .find(|check| check.id == "drive")
        .expect("Drive-Prüfung fehlt");
    assert!(!drive.ok);
    assert_eq!(drive.code.as_deref(), Some("check_service_disabled"));
    let params = drive.params.as_ref().expect("Parameter fehlen");
    assert_eq!(params["service"], "drive");
    assert_eq!(params["api"], "Google Drive API");
    assert!(checks
        .iter()
        .filter(|check| check.id != "drive")
        .all(|check| check.ok));

    assert!(state.complete_setup().unwrap_err().is("services_unverified"));
    assert!(!state.setup_status().completed);
    std::fs::remove_dir_all(dir).ok();
}
