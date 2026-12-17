use crate::error::{cancelled, invalid_response, timeout, AppResult, ErrorDto};
use crate::oauth::callback::{validate_redirect_url, LoopbackServer, ANDROID_CALLBACK_PATH};
use crate::oauth::client_config::ClientConfig;
use crate::oauth::pkce::Pkce;
use crate::oauth::state::FlowState;
use crate::oauth::token::{TokenClient, TokenResponse};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

/// Scopes der Dienste, die Gotama nutzt.
pub const TASKS_SCOPE: &str = "https://www.googleapis.com/auth/tasks";
pub const GMAIL_MODIFY_SCOPE: &str = "https://www.googleapis.com/auth/gmail.modify";
pub const GMAIL_SEND_SCOPE: &str = "https://www.googleapis.com/auth/gmail.send";
pub const CALENDAR_EVENTS_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events";
pub const CALENDAR_LIST_SCOPE: &str =
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly";
pub const DRIVE_FILE_SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
pub const DRIVE_READONLY_SCOPE: &str = "https://www.googleapis.com/auth/drive.readonly";
pub const DOCUMENTS_SCOPE: &str = "https://www.googleapis.com/auth/documents";

/// Diese Scopes müssen nach der Zustimmung alle erteilt sein.
pub const REQUIRED_SCOPES: [&str; 8] = [
    TASKS_SCOPE,
    GMAIL_MODIFY_SCOPE,
    GMAIL_SEND_SCOPE,
    CALENDAR_EVENTS_SCOPE,
    CALENDAR_LIST_SCOPE,
    DRIVE_FILE_SCOPE,
    DRIVE_READONLY_SCOPE,
    DOCUMENTS_SCOPE,
];

/// Fest angeforderte Scopes. `openid email` liefert ausschließlich die
/// Kontoadresse für die Anzeige; die Identitätsscopes werden für keinen
/// Google-Aufruf benötigt.
pub const GOOGLE_SCOPES: &str = concat!(
    "https://www.googleapis.com/auth/tasks ",
    "https://www.googleapis.com/auth/gmail.modify ",
    "https://www.googleapis.com/auth/gmail.send ",
    "https://www.googleapis.com/auth/calendar.events ",
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly ",
    "https://www.googleapis.com/auth/drive.file ",
    "https://www.googleapis.com/auth/drive.readonly ",
    "https://www.googleapis.com/auth/documents ",
    "openid email"
);

/// Zeitlimit für den Browser. Danach wird der Loopback-Server geschlossen.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);

/// Rücksprung-Link und Schema für den Browser-Flow auf Android. Google nutzt
/// bei nativen Apps den umgekehrten Client-Namen als Custom Scheme.
pub fn android_redirect_uri(client_id: &str) -> Option<(String, String)> {
    let prefix = client_id.strip_suffix(".apps.googleusercontent.com")?;
    if prefix.is_empty()
        || !prefix
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
    {
        return None;
    }

    let scheme = format!("com.googleusercontent.apps.{prefix}");
    let redirect_uri = format!("{scheme}:{ANDROID_CALLBACK_PATH}");
    Some((redirect_uri, scheme))
}

/// Öffnet eine Adresse im Systembrowser. In der Anwendung ist das
/// `tauri-plugin-opener`; in Tests ein Ersatz ohne Browser.
pub trait BrowserOpener: Send + Sync {
    fn open(&self, url: &str) -> AppResult<()>;
}

#[derive(Debug)]
pub struct FlowOutcome {
    pub tokens: TokenResponse,
}

/// Vollständiger Authorization-Code-Flow mit PKCE (S256).
pub struct OAuthFlow<'a> {
    config: &'a ClientConfig,
    token_client: &'a TokenClient,
    opener: &'a dyn BrowserOpener,
    scopes: &'a str,
    limit: Duration,
    cancel: Option<Arc<AtomicBool>>,
}

impl<'a> OAuthFlow<'a> {
    pub fn new(
        config: &'a ClientConfig,
        token_client: &'a TokenClient,
        opener: &'a dyn BrowserOpener,
        scopes: &'a str,
        limit: Duration,
    ) -> Self {
        Self {
            config,
            token_client,
            opener,
            scopes,
            limit,
            cancel: None,
        }
    }

    /// Bricht das Warten auf den Browser-Callback ab. Der lokale Port wird
    /// danach geschlossen; die Oberfläche bleibt bedienbar.
    pub fn with_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    pub fn authorization_url(
        &self,
        redirect_uri: &str,
        state: &str,
        challenge: &str,
    ) -> AppResult<String> {
        let mut url = url::Url::parse(&self.config.auth_uri)
            .map_err(|_| ErrorDto::new("invalid_auth_uri"))?;

        {
            let mut query = url.query_pairs_mut();
            query.append_pair("response_type", "code");
            query.append_pair("client_id", &self.config.client_id);
            query.append_pair("redirect_uri", redirect_uri);
            query.append_pair("scope", self.scopes);
            query.append_pair("state", state);
            query.append_pair("code_challenge", challenge);
            query.append_pair("code_challenge_method", "S256");
            query.append_pair("access_type", "offline");
            // Vorhandene Rechte wiederverwenden; Google fragt nur Neues ab.
            query.append_pair("include_granted_scopes", "true");
            // Kontoauswahl anbieten, damit mehrere Profile möglich sind;
            // die Einwilligung bleibt für den Refresh-Token nötig.
            query.append_pair("prompt", "select_account consent");
        }

        Ok(url.to_string())
    }

    pub async fn run(&self) -> AppResult<FlowOutcome> {
        #[cfg(target_os = "android")]
        {
            return self.run_android().await;
        }
        #[cfg(not(target_os = "android"))]
        {
            return self.run_loopback().await;
        }
    }

    async fn finish(
        &self,
        code: String,
        verifier: &str,
        redirect_uri: &str,
    ) -> AppResult<FlowOutcome> {
        let tokens = self
            .token_client
            .exchange_code(self.config, &code, verifier, redirect_uri)
            .await?;

        if tokens.access_token.is_empty() {
            return Err(invalid_response());
        }

        Ok(FlowOutcome { tokens })
    }

    /// Browser-Flow auf Android: Der Standardbrowser (Custom Tab) öffnet die
    /// Zustimmung, Google leitet über das Custom Scheme zurück in die App.
    #[cfg(target_os = "android")]
    async fn run_android(&self) -> AppResult<FlowOutcome> {
        let (redirect_uri, scheme) = android_redirect_uri(&self.config.client_id)
            .ok_or_else(|| ErrorDto::new("invalid_config"))?;
        let pkce = Pkce::generate()?;
        let state = FlowState::generate()?;
        let url = self.authorization_url(&redirect_uri, state.value(), pkce.challenge())?;

        crate::android_oauth::clear_callbacks();
        self.opener.open(&url)?;

        let expected_state = state.value().to_string();
        let deadline = tokio::time::Instant::now() + self.limit;
        let code = loop {
            if let Some(raw_url) = crate::android_oauth::take_callback() {
                break validate_redirect_url(&raw_url, &scheme, &expected_state)?;
            }

            if self
                .cancel
                .as_ref()
                .map(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
                .unwrap_or(false)
            {
                return Err(cancelled());
            }

            if tokio::time::Instant::now() >= deadline || state.is_expired() {
                return Err(timeout());
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        };

        self.finish(code, pkce.verifier(), &redirect_uri).await
    }

    async fn run_loopback(&self) -> AppResult<FlowOutcome> {
        let server = LoopbackServer::bind()?;
        let redirect_uri = server.redirect_uri();

        let pkce = Pkce::generate()?;
        let state = FlowState::generate()?;
        let url = self.authorization_url(&redirect_uri, state.value(), pkce.challenge())?;

        self.opener.open(&url)?;

        let expected_state = state.value().to_string();
        let limit = self.limit;
        let cancel = self.cancel.clone();
        let code = tauri::async_runtime::spawn_blocking(move || {
            server.wait_for_code_cancellable(&expected_state, limit, cancel.as_deref())
        })
        .await
        .map_err(|_| ErrorDto::new("login_aborted"))??;

        if state.is_expired() {
            return Err(timeout());
        }

        self.finish(code, pkce.verifier(), &redirect_uri).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::callback::send_test_request;
    use crate::oauth::pkce::challenge_for;
    use crate::test_support::{MockResponse, MockServer};
    use std::sync::Mutex;
    use tauri::async_runtime::block_on;

    struct TestBrowser {
        query: String,
        record: Mutex<Option<String>>,
        fail: bool,
    }

    impl TestBrowser {
        fn answering(query: &str) -> Self {
            Self {
                query: query.to_string(),
                record: Mutex::new(None),
                fail: false,
            }
        }

        fn silent() -> Self {
            Self {
                query: String::new(),
                record: Mutex::new(None),
                fail: false,
            }
        }

        fn failing() -> Self {
            Self {
                query: String::new(),
                record: Mutex::new(None),
                fail: true,
            }
        }

        fn recorded(&self) -> Option<String> {
            self.record.lock().unwrap().clone()
        }
    }

    impl BrowserOpener for TestBrowser {
        fn open(&self, url: &str) -> AppResult<()> {
            if self.fail {
                return Err(ErrorDto::new("internal"));
            }

            *self.record.lock().unwrap() = Some(url.to_string());

            if self.query.is_empty() {
                return Ok(());
            }

            let parsed = url::Url::parse(url).unwrap();
            let mut redirect = String::new();
            let mut state = String::new();
            for (key, value) in parsed.query_pairs() {
                match key.as_ref() {
                    "redirect_uri" => redirect = value.into_owned(),
                    "state" => state = value.into_owned(),
                    _ => {}
                }
            }

            let query = self
                .query
                .replace("{state}", &state)
                .replace("{code}", "test-code");
            let target = url::Url::parse(&redirect).unwrap();

            std::thread::spawn(move || {
                if let Some(port) = target.port() {
                    let path = format!("{}?{}", target.path(), query);
                    let _ = send_test_request(port, &path);
                }
            });

            Ok(())
        }
    }

    #[test]
    fn builds_android_redirect_uri() {
        let (redirect, scheme) =
            android_redirect_uri("123456789012-test.apps.googleusercontent.com").unwrap();

        assert_eq!(scheme, "com.googleusercontent.apps.123456789012-test");
        assert_eq!(
            redirect,
            "com.googleusercontent.apps.123456789012-test:/oauth2redirect"
        );
        assert!(android_redirect_uri("not-a-google-client").is_none());
    }

    fn config(base: &str) -> ClientConfig {
        ClientConfig {
            client_id: "123456789012-test.apps.googleusercontent.com".to_string(),
            client_secret: Some("secret-value".to_string()),
            project_id: Some("test-project".to_string()),
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_uri: format!("{base}/token"),
        }
    }

    fn http() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()
    }

    fn success_body() -> String {
        r#"{"access_token":"access-1","expires_in":3599,"refresh_token":"refresh-1","scope":"https://www.googleapis.com/auth/tasks","token_type":"Bearer"}"#.to_string()
    }

    fn run_flow(
        server: &MockServer,
        browser: &TestBrowser,
        limit: Duration,
    ) -> AppResult<FlowOutcome> {
        let config = config(&server.base_url());
        let client = TokenClient::with_endpoints(
            http(),
            format!("{}/token", server.base_url()),
            format!("{}/revoke", server.base_url()),
        );
        let flow = OAuthFlow::new(&config, &client, browser, TASKS_SCOPE, limit);

        block_on(flow.run())
    }

    #[test]
    fn completes_flow_and_binds_pkce_to_exchange() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let browser = TestBrowser::answering("code={code}&state={state}");

        let outcome = run_flow(&server, &browser, Duration::from_secs(3)).unwrap();

        assert_eq!(outcome.tokens.access_token, "access-1");
        assert_eq!(outcome.tokens.refresh_token.as_deref(), Some("refresh-1"));

        let auth_url = browser.recorded().unwrap();
        let parsed = url::Url::parse(&auth_url).unwrap();
        let params: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();

        assert_eq!(params.get("response_type").map(String::as_str), Some("code"));
        assert_eq!(params.get("code_challenge_method").map(String::as_str), Some("S256"));
        assert_eq!(params.get("scope").map(String::as_str), Some(TASKS_SCOPE));
        assert_eq!(params.get("access_type").map(String::as_str), Some("offline"));
        assert_eq!(
            params.get("prompt").map(String::as_str),
            Some("select_account consent")
        );
        assert_eq!(params.get("include_granted_scopes").map(String::as_str), Some("true"));

        let redirect_uri = params.get("redirect_uri").expect("redirect_uri fehlt");
        assert!(redirect_uri.starts_with("http://127.0.0.1:"));
        assert!(redirect_uri.ends_with("/oauth2/callback"));

        let challenge = params.get("code_challenge").unwrap();
        let request = server.last_request().unwrap();
        let verifier = request
            .body
            .split('&')
            .find_map(|pair| pair.strip_prefix("code_verifier="))
            .expect("code_verifier fehlt");
        assert_eq!(challenge_for(verifier), *challenge);
        assert!(request.body.contains("code=test-code"));
    }

    #[test]
    fn reports_denied_consent() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let browser = TestBrowser::answering("error=access_denied&state={state}");

        let error = run_flow(&server, &browser, Duration::from_secs(3)).unwrap_err();
        assert!(error.is("consent_denied"));
        assert!(server.last_request().is_none());
    }

    #[test]
    fn rejects_wrong_state_before_exchange() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let browser = TestBrowser::answering("code={code}&state=falscher-state");

        let error = run_flow(&server, &browser, Duration::from_secs(3)).unwrap_err();
        assert!(error.is("state_mismatch"));
        assert!(server.last_request().is_none());
    }

    #[test]
    fn times_out_when_browser_never_answers() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let browser = TestBrowser::silent();

        let error = run_flow(&server, &browser, Duration::from_millis(150)).unwrap_err();
        assert!(error.is("timeout"));
    }

    #[test]
    fn stops_when_browser_cannot_open() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let browser = TestBrowser::failing();

        let error = run_flow(&server, &browser, Duration::from_secs(1)).unwrap_err();
        assert!(error.is("internal"));
    }

    #[test]
    fn maps_revoked_grant_during_exchange() {
        let server = MockServer::start(vec![MockResponse::json(
            400,
            r#"{"error":"invalid_grant"}"#,
        )]);
        let browser = TestBrowser::answering("code={code}&state={state}");

        let error = run_flow(&server, &browser, Duration::from_secs(3)).unwrap_err();
        assert!(error.is("invalid_code"));
    }

    #[test]
    fn flow_accepts_only_one_callback() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let browser = TestBrowser::answering("code={code}&state={state}");

        run_flow(&server, &browser, Duration::from_secs(3)).unwrap();

        let auth_url = browser.recorded().unwrap();
        let redirect_uri = url::Url::parse(&auth_url)
            .unwrap()
            .query_pairs()
            .find_map(|(key, value)| (key == "redirect_uri").then(|| value.into_owned()))
            .unwrap();
        let port = url::Url::parse(&redirect_uri).unwrap().port().unwrap();

        let late = send_test_request(port, "/oauth2/callback?code=late&state=late");
        assert!(late.is_empty() || late.starts_with("HTTP/1.1 4") || late.starts_with("HTTP/1.1 5"));
    }
}
