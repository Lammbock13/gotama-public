use crate::error::{
    forbidden, not_configured, not_connected, storage_unavailable, AppResult, ErrorDto,
};
use crate::google::calendar::CALENDAR_BASE;
use crate::google::check::ServiceCheck;
use crate::google::drive::DRIVE_BASE;
use crate::google::gmail::GMAIL_BASE;
use crate::google::tasks::{TasksClient, TASKS_BASE};
use crate::google::DOCS_BASE;
use crate::oauth::client_config::{default_config_path, write_private, ClientConfig};
use crate::oauth::flow::{
    BrowserOpener, OAuthFlow, DEFAULT_TIMEOUT, GOOGLE_SCOPES, REQUIRED_SCOPES, TASKS_SCOPE,
};
use crate::oauth::token::TokenClient;
use crate::secrets::{TokenStore, ACCOUNT_KEY};
use crate::session::Session;
use crate::setup::{self, SetupStatus};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LEGACY_META_FILE: &str = "connection.json";
const PROFILES_FILE: &str = "profiles.json";
const PROFILES_VERSION: u32 = 1;


#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionStatus {
    pub configured: bool,
    pub connected: bool,
    pub persistent: bool,
    pub connected_at: Option<u64>,
    pub scopes: Vec<String>,
    pub storage_available: bool,
    pub needs_reauth: bool,
    pub account_note_code: String,
    /// Nur wenn Google eine bestätigte Adresse im ID-Token liefert.
    pub account_email: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: String,
    pub account_email: Option<String>,
    pub connected_at: Option<u64>,
    pub scopes: Vec<String>,
    pub active: bool,
    pub persistent: bool,
    pub connected: bool,
    pub needs_reauth: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectOutcome {
    pub revoked: bool,
    pub warning: Option<ErrorDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResult {
    pub ok: bool,
    pub list_count: usize,
}

/// Altes Format mit einem einzigen Konto. Wird nur noch gelesen, damit
/// bestehende Installationen ihr Konto behalten.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionMeta {
    #[serde(default)]
    connected_at: Option<u64>,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    account_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileMeta {
    id: String,
    #[serde(default)]
    connected_at: Option<u64>,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    account_email: Option<String>,
    #[serde(default)]
    needs_reauth: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfilesFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    active_id: Option<String>,
    #[serde(default)]
    profiles: Vec<ProfileMeta>,
}

/// Zustand der Anwendung. Alle vertraulichen Werte liegen in `Session` oder im
/// Schlüsselspeicher; die Oberfläche sieht nur die Strukturen aus diesem Modul.
/// Jedes Profil hat einen eigenen Eintrag im Schlüsselspeicher.
pub struct AppState {
    config_path: PathBuf,
    meta_path: PathBuf,
    profiles_path: PathBuf,
    store: Arc<dyn TokenStore>,
    session: Session,
    http: reqwest::Client,
    tasks_base: String,
    gmail_base: String,
    calendar_base: String,
    drive_base: String,
    docs_base: String,
    oauth_timeout: Duration,
    /// Bricht ein laufendes Warten auf den Browser-Callback ab.
    cancel: Arc<AtomicBool>,
    /// Gesetzt, sobald alle Dienste einmal erfolgreich geantwortet haben.
    /// Nur dann darf die Einrichtung abgeschlossen werden.
    services_verified: AtomicBool,
    /// Lokaler, verschlüsselter Cache für Google-Daten (ADR 0011).
    cache: Option<crate::cache::Cache>,
    /// Kurzlebiger Zwischenspeicher des Verbindungsstatus, damit nicht jede
    /// Ansicht erneut im Systemschlüsselspeicher liest.
    status_cache: Mutex<Option<ConnectionStatus>>,
}

impl AppState {
    pub fn new(config_dir: PathBuf, store: Arc<dyn TokenStore>) -> Self {
        Self::with_options(config_dir, store, TASKS_BASE.to_string(), DEFAULT_TIMEOUT)
    }

    pub fn with_options(
        config_dir: PathBuf,
        store: Arc<dyn TokenStore>,
        tasks_base: String,
        oauth_timeout: Duration,
    ) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Gotama/0.1.10")
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();

        let cache = crate::cache::Cache::open(&config_dir, Arc::clone(&store));

        Self {
            config_path: default_config_path(&config_dir),
            meta_path: config_dir.join(LEGACY_META_FILE),
            profiles_path: config_dir.join(PROFILES_FILE),
            store,
            cache,
            status_cache: Mutex::new(None),
            session: Session::new(),
            http,
            tasks_base,
            gmail_base: GMAIL_BASE.to_string(),
            calendar_base: CALENDAR_BASE.to_string(),
            drive_base: DRIVE_BASE.to_string(),
            docs_base: DOCS_BASE.to_string(),
            oauth_timeout,
            cancel: Arc::new(AtomicBool::new(false)),
            services_verified: AtomicBool::new(false),
        }
    }

    /// Für Tests: alle Google-Dienste zeigen auf denselben lokalen Mock.
    #[cfg(test)]
    pub fn with_google_bases(mut self, base: &str) -> Self {
        self.gmail_base = format!("{base}/gmail");
        self.calendar_base = format!("{base}/calendar");
        self.drive_base = format!("{base}/drive");
        self.docs_base = format!("{base}/docs");
        self
    }

    #[cfg(test)]
    pub fn config_path(&self) -> &std::path::Path {
        &self.config_path
    }

    pub fn tasks(&self) -> TasksClient {
        TasksClient::new(self.http.clone(), self.tasks_base.clone())
    }

    /// HTTP-Client für Google-Aufrufe.
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn tasks_base_url(&self) -> &str {
        &self.tasks_base
    }

    fn active_profile_id(&self) -> Option<String> {
        let file = self.load_profiles();
        active_id(&file).map(str::to_string)
    }

    /// Liest einen Eintrag aus dem lokalen Cache des aktiven Kontos.
    pub fn cache_get(&self, kind: &str, key: &str) -> Option<(String, u64)> {
        let profile = self.active_profile_id()?;
        self.cache.as_ref()?.get(&profile, kind, key)
    }

    /// Schreibt einen Eintrag in den lokalen Cache des aktiven Kontos.
    pub fn cache_put(&self, kind: &str, key: &str, json: &str) {
        if let Some(profile) = self.active_profile_id() {
            if let Some(cache) = &self.cache {
                cache.put(&profile, kind, key, json);
            }
        }
    }

    /// Verwirft Einträge bestimmter Arten für das aktive Konto.
    pub fn cache_invalidate(&self, kinds: &[&str]) {
        if let Some(profile) = self.active_profile_id() {
            if let Some(cache) = &self.cache {
                cache.invalidate_kinds(&profile, kinds);
            }
        }
    }

    fn cache_clear_profile(&self, profile: &str) {
        if let Some(cache) = &self.cache {
            cache.clear_profile(profile);
        }
    }

    #[cfg(test)]
    pub fn cache_backdate(&self, kind: &str, key: &str, secs: u64) {
        if let Some(profile) = self.active_profile_id() {
            if let Some(cache) = &self.cache {
                cache.backdate(&profile, kind, key, secs);
            }
        }
    }

    /// Verbindungsstatus aus dem Arbeitsspeicher. Wird bei Anmeldung,
    /// Trennen und Kontowechsel verworfen.
    pub fn cached_status(&self) -> ConnectionStatus {
        if let Ok(guard) = self.status_cache.lock() {
            if let Some(status) = guard.as_ref() {
                return status.clone();
            }
        }
        let status = self.status();
        if let Ok(mut guard) = self.status_cache.lock() {
            *guard = Some(status.clone());
        }
        status
    }

    fn invalidate_status_cache(&self) {
        if let Ok(mut guard) = self.status_cache.lock() {
            *guard = None;
        }
    }

    pub fn gmail_base(&self) -> &str {
        &self.gmail_base
    }

    pub fn calendar_base(&self) -> &str {
        &self.calendar_base
    }

    pub fn drive_base(&self) -> &str {
        &self.drive_base
    }

    pub fn docs_base(&self) -> &str {
        &self.docs_base
    }

    /// Prüft jeden Dienst mit einem echten Aufruf. Nur wenn alle antworten,
    /// gilt die Einrichtung als prüfbar.
    pub async fn check_services(&self) -> AppResult<Vec<ServiceCheck>> {
        if !self.status().connected {
            self.services_verified.store(false, Ordering::Relaxed);
            return Err(not_connected());
        }
        let checks = crate::google::check::run(self).await;
        let all_ok = checks.iter().all(|check| check.ok);
        self.services_verified.store(all_ok, Ordering::Relaxed);
        Ok(checks)
    }

    /// Der Google-Zugang. Eine eigene Datei des Kunden hat Vorrang; sonst gilt
    /// der Client, der im Programm eingebaut ist. Beim ersten Start ist keine
    /// Datei nötig.
    pub fn client_config(&self) -> AppResult<ClientConfig> {
        if self.config_path.exists() {
            return ClientConfig::load(&self.config_path);
        }
        ClientConfig::product().ok_or_else(not_configured)
    }

    pub async fn connect(&self, opener: &dyn BrowserOpener) -> AppResult<ConnectionStatus> {
        self.connect_inner(false, opener).await
    }

    /// Fügt ein weiteres Google-Konto als eigenes Profil hinzu und aktiviert
    /// es. Gleiche Adresse wie ein vorhandenes Profil aktualisiert dieses.
    pub async fn add_profile(&self, opener: &dyn BrowserOpener) -> AppResult<ConnectionStatus> {
        self.connect_inner(true, opener).await
    }

    /// Bricht das Warten auf die Browser-Bestätigung ab. Ein laufender
    /// OAuth-Aufruf endet mit dem Fehler `cancelled`.
    pub fn cancel_connect(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    async fn connect_inner(
        &self,
        add_new: bool,
        opener: &dyn BrowserOpener,
    ) -> AppResult<ConnectionStatus> {
        let config = self.client_config()?;
        self.connect_with(config, add_new, opener).await
    }

    async fn connect_with(
        &self,
        config: ClientConfig,
        add_new: bool,
        opener: &dyn BrowserOpener,
    ) -> AppResult<ConnectionStatus> {
        let existing = self.load_profiles();
        if add_new && !existing.profiles.is_empty() && !self.store.is_available() {
            return Err(storage_unavailable());
        }

        self.cancel.store(false, Ordering::Relaxed);

        let token_client = TokenClient::for_config(self.http.clone(), &config)?;
        let flow = OAuthFlow::new(&config, &token_client, opener, GOOGLE_SCOPES, self.oauth_timeout)
            .with_cancel(Arc::clone(&self.cancel));
        let outcome = flow.run().await?;

        if !REQUIRED_SCOPES
            .iter()
            .all(|scope| outcome.tokens.has_scope(scope))
        {
            return Err(forbidden());
        }

        let refresh_token = outcome
            .tokens
            .refresh_token
            .clone()
            .ok_or_else(|| ErrorDto::new("no_refresh_token"))?;

        let email = outcome.tokens.account_email();
        let scopes = outcome.tokens.granted_scopes();
        let mut file = self.load_profiles();

        let existing_by_email = find_by_email(&file, email.as_deref()).map(|found| found.id.clone());
        let existing_id = if add_new {
            existing_by_email
        } else {
            active_id(&file)
                .map(str::to_string)
                .or(existing_by_email)
        };

        let target_id = match existing_id {
            Some(id) => id,
            None => {
                let id = if file.profiles.is_empty() {
                    ACCOUNT_KEY.to_string()
                } else {
                    generate_profile_id()
                };
                file.profiles.push(ProfileMeta {
                    id: id.clone(),
                    connected_at: None,
                    scopes: Vec::new(),
                    account_email: None,
                    needs_reauth: false,
                });
                id
            }
        };

        self.session.clear();
        let persistent = self.remember_refresh(&target_id, &refresh_token);
        self.session
            .set_access(&outcome.tokens.access_token, outcome.tokens.expires_in);
        self.session.set_reauth_required(false);

        if let Some(profile) = file.profiles.iter_mut().find(|entry| entry.id == target_id) {
            profile.connected_at = Some(now_seconds());
            profile.scopes = scopes;
            profile.account_email = email;
            profile.needs_reauth = false;
        }
        file.version = PROFILES_VERSION;
        file.active_id = Some(target_id);
        self.save_profiles(&file)?;
        self.services_verified.store(false, Ordering::Relaxed);
        self.invalidate_status_cache();

        let mut status = self.status();
        status.persistent = persistent;
        Ok(status)
    }

    /// Zustand der Ersteinrichtung. Der Assistent erscheint automatisch nur,
    /// wenn weder Merker noch vollständige Verbindung vorhanden sind.
    pub fn setup_status(&self) -> SetupStatus {
        let marker = setup::read(&self.setup_marker_path());
        let connection = self.cached_status();
        let configured = connection.configured;
        let connected = connection.connected;
        let completed = marker.completed_at.is_some();
        let dismissed = !completed && marker.dismissed_at.is_some();

        SetupStatus {
            completed,
            dismissed,
            show_wizard: !completed && !dismissed && !(configured && connected),
            completed_at: marker.completed_at,
            configured,
            connected,
        }
    }

    /// Schließt die Einrichtung ab. Ohne angemeldetes Konto und ohne
    /// erfolgreiche Prüfung aller Dienste gibt es keinen Abschluss.
    pub fn complete_setup(&self) -> AppResult<SetupStatus> {
        if !self.status().connected {
            return Err(not_connected());
        }
        if !self.services_verified.load(Ordering::Relaxed) {
            return Err(ErrorDto::new("services_unverified"));
        }

        setup::write_completed(&self.setup_marker_path())?;
        Ok(self.setup_status())
    }

    /// Merkt „Später einrichten“. Der Assistent erscheint dann nicht erneut
    /// automatisch; die Einstellungen können ihn jederzeit wieder öffnen.
    pub fn dismiss_setup(&self) -> AppResult<SetupStatus> {
        if setup::read(&self.setup_marker_path()).completed_at.is_none() {
            setup::write_dismissed(&self.setup_marker_path())?;
        }
        Ok(self.setup_status())
    }

    /// Entfernt den Merker, damit der Assistent erneut startet. Verbindung und
    /// Client-Konfiguration bleiben unverändert.
    pub fn reset_setup(&self) -> AppResult<SetupStatus> {
        setup::remove_marker(&self.setup_marker_path())?;
        self.services_verified.store(false, Ordering::Relaxed);
        Ok(self.setup_status())
    }

    fn setup_marker_path(&self) -> PathBuf {
        self.config_path.with_file_name(setup::SETUP_MARKER_FILE)
    }

    /// Liste aller Profile ohne Tokens. Jedes Profil zeigt nur seine eigene
    /// Adresse und seine eigenen Rechte.
    pub fn profiles(&self) -> Vec<ProfileSummary> {
        let file = self.load_profiles();
        let current = active_id(&file).map(str::to_string);
        let fallback = self.session.fallback_refresh().is_some();

        file.profiles
            .iter()
            .map(|profile| {
                let active = current.as_deref() == Some(profile.id.as_str());
                let stored = self.store.load(&profile.id).ok().flatten().is_some();
                let connected = stored || (active && fallback);
                ProfileSummary {
                    id: profile.id.clone(),
                    account_email: profile.account_email.clone(),
                    connected_at: profile.connected_at,
                    scopes: if connected {
                        profile.scopes.clone()
                    } else {
                        Vec::new()
                    },
                    active,
                    persistent: stored,
                    connected,
                    needs_reauth: profile.needs_reauth,
                }
            })
            .collect()
    }

    /// Wechselt das aktive Profil. Der Sitzungsspeicher wird geleert, damit
    /// kein Token oder Zwischenstand des alten Kontos weiterwirkt.
    pub fn switch_profile(&self, id: &str) -> AppResult<ConnectionStatus> {
        let mut file = self.load_profiles();
        if !file.profiles.iter().any(|profile| profile.id == id) {
            return Err(ErrorDto::new("profile_not_found"));
        }
        file.version = PROFILES_VERSION;
        file.active_id = Some(id.to_string());
        self.session.clear();
        self.services_verified.store(false, Ordering::Relaxed);
        self.save_profiles(&file)?;
        self.invalidate_status_cache();
        Ok(self.status())
    }

    pub async fn disconnect(&self) -> AppResult<DisconnectOutcome> {
        let file = self.load_profiles();
        let Some(active) = active_id(&file).map(str::to_string) else {
            self.session.clear();
            let _ = std::fs::remove_file(&self.meta_path);
            return Ok(DisconnectOutcome {
                revoked: false,
                warning: None,
            });
        };

        let refresh_token = self.store.load(&active).ok().flatten().or_else(|| {
            if active_id(&file) == Some(active.as_str()) {
                self.session.fallback_refresh()
            } else {
                None
            }
        });
        let mut revoked = false;
        let mut warning = None;

        if let Some(token) = refresh_token.as_deref() {
            match self.client_config() {
                Ok(config) => {
                    match TokenClient::for_config(self.http.clone(), &config) {
                        Ok(client) => match client.revoke(token).await {
                            Ok(()) => revoked = true,
                            Err(error) => warning = Some(error),
                        },
                        Err(error) => warning = Some(error),
                    }
                }
                Err(error) => warning = Some(error),
            }
        }

        let delete_result = self.store.delete(&active);
        self.cache_clear_profile(&active);
        self.session.clear();
        self.services_verified.store(false, Ordering::Relaxed);
        self.invalidate_status_cache();

        let mut file = self.load_profiles();
        file.profiles.retain(|profile| profile.id != active);
        file.active_id = file.profiles.first().map(|profile| profile.id.clone());
        file.version = PROFILES_VERSION;
        if active == ACCOUNT_KEY {
            let _ = std::fs::remove_file(&self.meta_path);
        }
        let save_result = self.save_profiles(&file);

        if let Err(error) = delete_result {
            return Err(error);
        }
        save_result?;

        Ok(DisconnectOutcome { revoked, warning })
    }

    pub async fn verify(&self) -> AppResult<VerifyResult> {
        let checks = self.check_services().await?;
        let failed: Vec<serde_json::Value> = checks
            .iter()
            .filter(|check| !check.ok)
            .map(|check| {
                json!({
                    "service": check.id,
                    "code": check.code,
                    "params": check.params,
                })
            })
            .collect();

        if !failed.is_empty() {
            return Err(ErrorDto::with_params(
                "services_unavailable",
                json!({ "failed": failed }),
            ));
        }

        Ok(VerifyResult {
            ok: true,
            list_count: checks.len(),
        })
    }

    pub fn status(&self) -> ConnectionStatus {
        let configured = self.client_config().is_ok();
        let file = self.load_profiles();
        let active = active_profile(&file);
        let stored = active.and_then(|profile| self.store.load(&profile.id).ok().flatten());
        let fallback = if active.is_some() {
            self.session.fallback_refresh()
        } else {
            None
        };
        let connected = stored.is_some() || fallback.is_some();

        let scopes = active
            .map(|profile| {
                if profile.scopes.is_empty() {
                    vec![TASKS_SCOPE.to_string()]
                } else {
                    profile.scopes.clone()
                }
            })
            .unwrap_or_default();

        let account_email = active
            .and_then(|profile| profile.account_email.clone())
            .filter(|_| connected);
        let needs_reauth = active.map(|profile| profile.needs_reauth).unwrap_or(false)
            || self.session.reauth_required();

        ConnectionStatus {
            configured,
            connected,
            persistent: stored.is_some(),
            connected_at: if connected {
                active.and_then(|profile| profile.connected_at)
            } else {
                None
            },
            scopes: if connected { scopes } else { Vec::new() },
            storage_available: self.store.is_available(),
            needs_reauth: if connected { false } else { needs_reauth },
            account_note_code: if account_email.is_some() {
                "email_confirmed".to_string()
            } else {
                "email_unknown".to_string()
            },
            account_email,
        }
    }

    pub fn refresh_token(&self) -> AppResult<Option<String>> {
        let file = self.load_profiles();
        let Some(profile) = active_profile(&file) else {
            return Ok(None);
        };
        match self.store.load(&profile.id) {
            Ok(Some(token)) => Ok(Some(token)),
            Ok(None) | Err(_) => Ok(self.session.fallback_refresh()),
        }
    }

    /// Holt ein gültiges Access-Token für das aktive Profil. Erneuert höchstens
    /// einmal gleichzeitig (Single-Flight) und hält das Token nur im
    /// Arbeitsspeicher.
    pub async fn access_token(&self, force_refresh: bool) -> AppResult<String> {
        if !force_refresh {
            if let Some(token) = self.session.cached_access() {
                return Ok(token);
            }
        }

        let _guard = self.session.refresh_guard().lock().await;

        if !force_refresh {
            if let Some(token) = self.session.cached_access() {
                return Ok(token);
            }
        }

        let config = self.client_config()?;
        let file = self.load_profiles();
        let Some(profile_id) = active_id(&file).map(str::to_string) else {
            return Err(not_connected());
        };
        let refresh_token = match self.store.load(&profile_id) {
            Ok(Some(token)) => token,
            Ok(None) | Err(_) => self
                .session
                .fallback_refresh()
                .ok_or_else(not_connected)?,
        };
        let client = TokenClient::for_config(self.http.clone(), &config)?;

        match client.refresh(&config, &refresh_token).await {
            Ok(tokens) => {
                if let Some(new_refresh) = tokens.refresh_token.as_deref() {
                    self.remember_refresh(&profile_id, new_refresh);
                }
                self.session
                    .set_access(&tokens.access_token, tokens.expires_in);
                self.session.set_reauth_required(false);
                self.mark_reauth(&profile_id, false);
                Ok(tokens.access_token)
            }
            Err(error) if error.is("needs_reauth") => {
                self.session.invalidate_access();
                self.session.set_reauth_required(true);
                self.session.set_fallback_refresh(None);
                let _ = self.store.delete(&profile_id);
                self.mark_reauth(&profile_id, true);
                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    fn remember_refresh(&self, key: &str, token: &str) -> bool {
        self.invalidate_status_cache();
        if !self.store.is_available() {
            self.session.set_fallback_refresh(Some(token));
            return false;
        }

        match self.store.store(key, token) {
            Ok(()) => {
                self.session.set_fallback_refresh(None);
                true
            }
            Err(_) => {
                self.session.set_fallback_refresh(Some(token));
                false
            }
        }
    }

    fn mark_reauth(&self, profile_id: &str, required: bool) {
        self.invalidate_status_cache();
        let mut file = self.load_profiles();
        if let Some(profile) = file.profiles.iter_mut().find(|entry| entry.id == profile_id) {
            if profile.needs_reauth != required {
                profile.needs_reauth = required;
                file.version = PROFILES_VERSION;
                let _ = self.save_profiles(&file);
            }
        }
    }

    /// Lädt die Profildatei. Fehlt sie, wird eine bestehende Einzelverbindung
    /// als Profil `primary` übernommen, ohne Werte zu verändern.
    fn load_profiles(&self) -> ProfilesFile {
        if let Ok(raw) = std::fs::read_to_string(&self.profiles_path) {
            if let Ok(mut file) = serde_json::from_str::<ProfilesFile>(&raw) {
                if file.version == PROFILES_VERSION {
                    let valid = file
                        .active_id
                        .as_deref()
                        .map(|id| file.profiles.iter().any(|profile| profile.id == id))
                        .unwrap_or(false);
                    if !valid {
                        file.active_id = file.profiles.first().map(|profile| profile.id.clone());
                    }
                    return file;
                }
            }
        }

        let legacy = self.load_legacy_meta();
        let has_primary = self.store.load(ACCOUNT_KEY).ok().flatten().is_some();
        if legacy.is_some() || has_primary {
            let meta = legacy.unwrap_or_default();
            let scopes = if meta.scopes.is_empty() {
                vec![TASKS_SCOPE.to_string()]
            } else {
                meta.scopes
            };
            return ProfilesFile {
                version: PROFILES_VERSION,
                active_id: Some(ACCOUNT_KEY.to_string()),
                profiles: vec![ProfileMeta {
                    id: ACCOUNT_KEY.to_string(),
                    connected_at: meta.connected_at,
                    scopes,
                    account_email: meta.account_email,
                    needs_reauth: false,
                }],
            };
        }

        ProfilesFile {
            version: PROFILES_VERSION,
            active_id: None,
            profiles: Vec::new(),
        }
    }

    fn save_profiles(&self, file: &ProfilesFile) -> AppResult<()> {
        if file.profiles.is_empty() {
            let _ = std::fs::remove_file(&self.profiles_path);
            return Ok(());
        }

        let payload = serde_json::to_vec_pretty(file)
            .map_err(|_| ErrorDto::new("profiles_not_saveable"))?;
        write_private(&self.profiles_path, &payload)
    }

    fn load_legacy_meta(&self) -> Option<ConnectionMeta> {
        let raw = std::fs::read_to_string(&self.meta_path).ok()?;
        serde_json::from_str(&raw).ok()
    }
}

impl crate::google::tasks::TokenSource for AppState {
    fn token<'a>(
        &'a self,
        force_refresh: bool,
    ) -> Pin<Box<dyn Future<Output = AppResult<String>> + Send + 'a>> {
        Box::pin(async move { self.access_token(force_refresh).await })
    }
}

fn active_id(file: &ProfilesFile) -> Option<&str> {
    let id = file.active_id.as_deref()?;
    file.profiles
        .iter()
        .find(|profile| profile.id == id)
        .map(|profile| profile.id.as_str())
}

fn active_profile(file: &ProfilesFile) -> Option<&ProfileMeta> {
    let id = active_id(file)?;
    file.profiles.iter().find(|profile| profile.id == id)
}

fn find_by_email<'a>(file: &'a ProfilesFile, email: Option<&str>) -> Option<&'a ProfileMeta> {
    let email = email?;
    file.profiles.iter().find(|profile| {
        profile
            .account_email
            .as_deref()
            .map(|value| value.eq_ignore_ascii_case(email))
            .unwrap_or(false)
    })
}

fn generate_profile_id() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        bytes.copy_from_slice(&nanos.to_le_bytes()[..8]);
    }
    let mut id = String::from("p-");
    for byte in bytes {
        id.push_str(&format!("{byte:02x}"));
    }
    id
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
    use crate::error::AppResult;
    use crate::oauth::client_config::ClientConfig;
    use crate::oauth::callback::send_test_request;
    use crate::secrets::MemoryStore;
    use crate::test_support::{MockResponse, MockServer};
    use std::path::Path;
    use std::sync::Mutex;
    use tauri::async_runtime::block_on;

    struct RecordingBrowser {
        opened: Mutex<Vec<String>>,
    }

    impl BrowserOpener for RecordingBrowser {
        fn open(&self, url: &str) -> AppResult<()> {
            self.opened.lock().unwrap().push(url.to_string());
            Ok(())
        }
    }

    /// Simuliert einen Nutzer, der die Google-Zustimmung ablehnt.
    struct DenyingBrowser;

    impl BrowserOpener for DenyingBrowser {
        fn open(&self, url: &str) -> AppResult<()> {
            let parsed = url::Url::parse(url).map_err(|_| ErrorDto::new("internal"))?;
            let mut redirect = String::new();
            let mut state = String::new();
            for (key, value) in parsed.query_pairs() {
                match key.as_ref() {
                    "redirect_uri" => redirect = value.into_owned(),
                    "state" => state = value.into_owned(),
                    _ => {}
                }
            }

            let target = url::Url::parse(&redirect).map_err(|_| ErrorDto::new("internal"))?;
            std::thread::spawn(move || {
                if let Some(port) = target.port() {
                    let path = format!(
                        "{}?error=access_denied&state={state}",
                        target.path()
                    );
                    let _ = send_test_request(port, &path);
                }
            });
            Ok(())
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gotama-state-{name}-{}-{}",
            std::process::id(),
            now_seconds()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn config(server: &MockServer) -> ClientConfig {
        ClientConfig {
            client_id: "123456789012-test.apps.googleusercontent.com".to_string(),
            client_secret: Some("secret-value".to_string()),
            project_id: Some("test-project".to_string()),
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_uri: format!("{}/token", server.base_url()),
        }
    }

    fn state_with_config(
        dir: &Path,
        server: &MockServer,
        store: Arc<MemoryStore>,
        timeout: Duration,
    ) -> AppState {
        let state = AppState::with_options(
            dir.to_path_buf(),
            store,
            server.base_url(),
            timeout,
        );
        config(server).store(&state.config_path).unwrap();
        state
    }

    #[test]
    fn status_without_config_and_without_token() {
        // Ein Release-Bau enthält den Produkt-Client. Dann gibt es keinen
        // Zustand ohne Client, und dieser Test prüft nichts.
        if ClientConfig::product().is_some() {
            return;
        }

        let dir = temp_dir("empty");
        let state = AppState::with_options(
            dir.clone(),
            Arc::new(MemoryStore::available()),
            "http://127.0.0.1:1".to_string(),
            DEFAULT_TIMEOUT,
        );

        let status = state.status();
        assert!(!status.configured);
        assert!(!status.connected);
        assert!(!status.persistent);
        assert!(status.scopes.is_empty());
        assert_eq!(status.account_note_code, "email_unknown");
        assert!(status.account_email.is_none());
        assert!(state.client_config().is_err());
        assert!(state.profiles().is_empty());

        let setup = state.setup_status();
        assert!(!setup.completed);
        assert!(!setup.dismissed);
        assert!(setup.show_wizard);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn dismiss_prevents_another_automatic_wizard() {
        let dir = temp_dir("skip");
        let state = AppState::with_options(
            dir.clone(),
            Arc::new(MemoryStore::available()),
            "http://127.0.0.1:1".to_string(),
            DEFAULT_TIMEOUT,
        );

        let skipped = state.dismiss_setup().unwrap();
        assert!(!skipped.completed);
        assert!(skipped.dismissed);
        assert!(!skipped.show_wizard);

        // Neustart mit derselben Ablage.
        let restarted = AppState::with_options(
            dir.clone(),
            Arc::new(MemoryStore::available()),
            "http://127.0.0.1:1".to_string(),
            DEFAULT_TIMEOUT,
        );
        assert!(!restarted.setup_status().show_wizard);

        let reset = state.reset_setup().unwrap();
        assert!(reset.show_wizard);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn completion_without_a_connected_account_is_refused() {
        let dir = temp_dir("completion");
        let state = AppState::with_options(
            dir.clone(),
            Arc::new(MemoryStore::available()),
            "http://127.0.0.1:1".to_string(),
            DEFAULT_TIMEOUT,
        );

        let error = state.complete_setup().unwrap_err();
        assert!(error.is("not_connected"));
        assert!(!state.setup_status().completed);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn existing_connection_skips_the_automatic_wizard() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("existing");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();

        let setup = state.setup_status();
        assert!(!setup.completed);
        assert!(setup.configured);
        assert!(setup.connected);
        assert!(!setup.show_wizard);

        let profiles = state.profiles();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "primary");
        assert!(profiles[0].active);
        assert!(profiles[0].connected);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn legacy_connection_file_becomes_first_profile() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("legacy");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);
        let legacy = ConnectionMeta {
            connected_at: Some(123),
            scopes: vec![TASKS_SCOPE.to_string()],
            account_email: Some("alt@example.invalid".to_string()),
        };
        std::fs::write(&state.meta_path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        store.store(ACCOUNT_KEY, "refresh-old").unwrap();

        let status = state.status();
        assert!(status.connected);
        assert_eq!(status.account_email.as_deref(), Some("alt@example.invalid"));
        let profiles = state.profiles();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "primary");
        assert_eq!(profiles[0].account_email.as_deref(), Some("alt@example.invalid"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn connect_requires_client_config() {
        // Mit eingebautem Client gibt es keinen Zustand ohne Client.
        if ClientConfig::product().is_some() {
            return;
        }

        let dir = temp_dir("connect-none");
        let state = AppState::with_options(
            dir.clone(),
            Arc::new(MemoryStore::available()),
            "http://127.0.0.1:1".to_string(),
            Duration::from_millis(100),
        );
        let browser = RecordingBrowser {
            opened: Mutex::new(Vec::new()),
        };

        let error = block_on(state.connect(&browser)).unwrap_err();
        assert!(error.is("not_configured"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn connect_without_answer_times_out() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("connect-timeout");
        let state = state_with_config(
            &dir,
            &server,
            Arc::new(MemoryStore::available()),
            Duration::from_millis(120),
        );
        let browser = RecordingBrowser {
            opened: Mutex::new(Vec::new()),
        };

        let error = block_on(state.connect(&browser)).unwrap_err();
        assert!(error.is("timeout"));
        assert_eq!(browser.opened.lock().unwrap().len(), 1);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn access_token_without_connection_is_clear() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("no-token");
        let state = state_with_config(
            &dir,
            &server,
            Arc::new(MemoryStore::available()),
            DEFAULT_TIMEOUT,
        );

        let error = block_on(state.access_token(false)).unwrap_err();
        assert!(error.is("not_connected"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn access_token_refreshes_and_caches() {
        let server = MockServer::start(vec![MockResponse::json(
            200,
            r#"{"access_token":"access-1","expires_in":3599,"scope":"https://www.googleapis.com/auth/tasks"}"#,
        )]);
        let dir = temp_dir("refresh");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();

        let token = block_on(state.access_token(false)).unwrap();
        assert_eq!(token, "access-1");

        let cached = block_on(state.access_token(false)).unwrap();
        assert_eq!(cached, "access-1");
        assert_eq!(server.requests().len(), 1);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn revoked_refresh_token_clears_connection() {
        let server = MockServer::start(vec![MockResponse::json(
            400,
            r#"{"error":"invalid_grant"}"#,
        )]);
        let dir = temp_dir("revoked");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();

        let error = block_on(state.access_token(false)).unwrap_err();
        assert!(error.is("needs_reauth"));
        assert!(store.load(ACCOUNT_KEY).unwrap().is_none());
        assert!(state.status().needs_reauth);
        assert!(!state.status().connected);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn connection_is_session_only_without_storage() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("session-only");
        let store = Arc::new(MemoryStore::unavailable());
        let state = state_with_config(&dir, &server, store, DEFAULT_TIMEOUT);
        let legacy = ConnectionMeta {
            connected_at: Some(99),
            scopes: vec![TASKS_SCOPE.to_string()],
            account_email: None,
        };
        std::fs::write(&state.meta_path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        state.session.set_fallback_refresh(Some("refresh-session"));

        let status = state.status();
        assert!(status.connected);
        assert!(!status.persistent);
        assert!(!status.storage_available);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn disconnect_revokes_and_removes_local_state() {
        let server = MockServer::start(vec![MockResponse::json(200, "{}")]);
        let dir = temp_dir("disconnect");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();

        let outcome = block_on(state.disconnect()).unwrap();

        assert!(outcome.revoked);
        assert!(outcome.warning.is_none());
        assert!(store.load(ACCOUNT_KEY).unwrap().is_none());
        assert!(!state.status().connected);
        assert!(state.profiles().is_empty());

        let request = server.last_request().unwrap();
        assert_eq!(request.path, "/revoke");
        assert!(request.body.contains("token=refresh-1"));

        std::fs::remove_dir_all(dir).ok();
    }

    /// Zwei Profile bekommen getrennte Einträge im Schlüsselspeicher. Ein
    /// Wechsel ändert das aktive Konto und die Tokenquelle, ohne Tokens zu
    /// mischen.
    #[test]
    fn profiles_stay_separate_and_switch_cleanly() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("profiles");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);

        let file = ProfilesFile {
            version: PROFILES_VERSION,
            active_id: Some("primary".to_string()),
            profiles: vec![
                ProfileMeta {
                    id: "primary".to_string(),
                    connected_at: Some(10),
                    scopes: vec![TASKS_SCOPE.to_string()],
                    account_email: Some("eins@example.invalid".to_string()),
                    needs_reauth: false,
                },
                ProfileMeta {
                    id: "p-zwei".to_string(),
                    connected_at: Some(20),
                    scopes: vec!["https://www.googleapis.com/auth/gmail.modify".to_string()],
                    account_email: Some("zwei@example.invalid".to_string()),
                    needs_reauth: false,
                },
            ],
        };
        state.save_profiles(&file).unwrap();
        store.store("primary", "refresh-eins").unwrap();
        store.store("p-zwei", "refresh-zwei").unwrap();

        let status = state.status();
        assert_eq!(status.account_email.as_deref(), Some("eins@example.invalid"));
        assert_eq!(state.refresh_token().unwrap().as_deref(), Some("refresh-eins"));
        assert_eq!(state.profiles().len(), 2);
        assert!(state.profiles()[0].active);
        assert!(!state.profiles()[1].active);

        let switched = state.switch_profile("p-zwei").unwrap();
        assert_eq!(switched.account_email.as_deref(), Some("zwei@example.invalid"));
        assert_eq!(switched.scopes.len(), 1);
        assert!(switched.scopes[0].ends_with("/gmail.modify"));
        assert_eq!(state.refresh_token().unwrap().as_deref(), Some("refresh-zwei"));

        let error = state.switch_profile("fehlt").unwrap_err();
        assert!(error.is("profile_not_found"));

        // Trennen entfernt nur das aktive Profil; das andere bleibt.
        let outcome = block_on(state.disconnect()).unwrap();
        assert!(!outcome.revoked);
        assert!(store.load("p-zwei").unwrap().is_none());
        assert_eq!(store.load("primary").unwrap().as_deref(), Some("refresh-eins"));
        let after = state.status();
        assert!(after.connected);
        assert_eq!(after.account_email.as_deref(), Some("eins@example.invalid"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn session_only_storage_refuses_a_second_profile_connect() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("second-session-only");
        let store = Arc::new(MemoryStore::unavailable());
        let state = state_with_config(&dir, &server, store, Duration::from_millis(100));
        let file = ProfilesFile {
            version: PROFILES_VERSION,
            active_id: Some("primary".to_string()),
            profiles: vec![ProfileMeta {
                id: "primary".to_string(),
                connected_at: Some(10),
                scopes: vec![TASKS_SCOPE.to_string()],
                account_email: None,
                needs_reauth: false,
            }],
        };
        state.save_profiles(&file).unwrap();
        state.session.set_fallback_refresh(Some("refresh-session"));

        let browser = RecordingBrowser {
            opened: Mutex::new(Vec::new()),
        };
        let error = block_on(state.add_profile(&browser)).unwrap_err();
        assert!(error.is("storage_unavailable"));
        assert!(browser.opened.lock().unwrap().is_empty());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn denied_consent_writes_no_profile_and_no_token() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("denied-consent");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), Duration::from_secs(3));

        let error = block_on(state.connect(&DenyingBrowser)).unwrap_err();

        assert!(error.is("consent_denied"));
        assert!(server.requests().is_empty());
        assert!(!dir.join("profiles.json").exists());
        assert!(store.load(ACCOUNT_KEY).unwrap().is_none());
        assert!(state.profiles().is_empty());
        assert!(!state.status().connected);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn denied_add_profile_keeps_existing_account() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("denied-add");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), Duration::from_secs(3));
        let file = ProfilesFile {
            version: PROFILES_VERSION,
            active_id: Some(ACCOUNT_KEY.to_string()),
            profiles: vec![ProfileMeta {
                id: ACCOUNT_KEY.to_string(),
                connected_at: Some(10),
                scopes: vec![TASKS_SCOPE.to_string()],
                account_email: Some("eins@example.invalid".to_string()),
                needs_reauth: false,
            }],
        };
        state.save_profiles(&file).unwrap();
        store.store(ACCOUNT_KEY, "refresh-existing").unwrap();
        let before = std::fs::read_to_string(dir.join("profiles.json")).unwrap();

        let error = block_on(state.add_profile(&DenyingBrowser)).unwrap_err();

        assert!(error.is("consent_denied"));
        assert!(server.requests().is_empty());
        assert_eq!(
            store.load(ACCOUNT_KEY).unwrap().as_deref(),
            Some("refresh-existing")
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("profiles.json")).unwrap(),
            before
        );
        let status = state.status();
        assert!(status.connected);
        assert_eq!(status.account_email.as_deref(), Some("eins@example.invalid"));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn profile_file_is_private_and_contains_no_tokens() {
        let server = MockServer::start(vec![]);
        let dir = temp_dir("profiles-private");
        let store = Arc::new(MemoryStore::available());
        let state = state_with_config(&dir, &server, store.clone(), DEFAULT_TIMEOUT);
        let file = ProfilesFile {
            version: PROFILES_VERSION,
            active_id: Some(ACCOUNT_KEY.to_string()),
            profiles: vec![ProfileMeta {
                id: ACCOUNT_KEY.to_string(),
                connected_at: Some(10),
                scopes: vec![TASKS_SCOPE.to_string()],
                account_email: Some("eins@example.invalid".to_string()),
                needs_reauth: false,
            }],
        };
        state.save_profiles(&file).unwrap();
        store.store(ACCOUNT_KEY, "refresh-hidden").unwrap();

        let path = dir.join("profiles.json");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("eins@example.invalid"));
        assert!(!raw.contains("refresh-hidden"));
        assert!(!raw.contains("refresh_token"));
        assert!(!raw.contains("access_token"));
        assert!(!raw.contains("client_secret"));

        let before = raw.clone();
        let error = state.switch_profile("../../outside").unwrap_err();
        assert!(error.is("profile_not_found"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

        std::fs::remove_dir_all(dir).ok();
    }
}
