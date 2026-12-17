use crate::error::{
    api_error, consent_denied, forbidden as forbidden_error, invalid_code, invalid_config,
    invalid_response, needs_reauth, network, rate_limited, AppResult, ErrorDto,
};
use crate::oauth::client_config::{revoke_uri_for, ClientConfig};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Ein ID-Token ist kurz. Alles darüber wird nicht ausgewertet.
const MAX_ID_TOKEN_BYTES: usize = 8 * 1024;

/// Antwort des Token-Endpunkts. Tokens werden nie protokolliert oder angezeigt.
#[derive(Clone, Deserialize, Serialize)]
pub struct TokenResponse {
    #[serde(default)]
    pub token_type: Option<String>,
    pub access_token: String,
    #[serde(default)]
    pub expires_in: Option<u64>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    /// OpenID-ID-Token. Wird nur für die Kontoadresse ausgewertet und nie
    /// gespeichert oder protokolliert.
    #[serde(default)]
    pub id_token: Option<String>,
}

impl fmt::Debug for TokenResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenResponse")
            .field("token_type", &self.token_type)
            .field("access_token", &"[vertraulich]")
            .field("expires_in", &self.expires_in)
            .field("refresh_token", &self.refresh_token.as_ref().map(|_| "[vertraulich]"))
            .field("scope", &self.scope)
            .field("id_token", &self.id_token.as_ref().map(|_| "[vertraulich]"))
            .finish()
    }
}

impl TokenResponse {
    pub fn granted_scopes(&self) -> Vec<String> {
        self.scope
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_string)
            .collect()
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.granted_scopes().iter().any(|granted| granted == scope)
    }

    /// Kontoadresse aus dem ID-Token. Das Token kommt direkt vom Token-Endpunkt
    /// über TLS; für die reine Anzeige ist keine Signaturprüfung nötig. Es wird
    /// nur eine bestätigte Adresse zurückgegeben.
    pub fn account_email(&self) -> Option<String> {
        let token = self.id_token.as_deref()?;
        if token.len() > MAX_ID_TOKEN_BYTES {
            return None;
        }

        let payload = token.split('.').nth(1)?;
        let raw = URL_SAFE_NO_PAD.decode(payload).ok()?;
        let claims: serde_json::Value = serde_json::from_slice(&raw).ok()?;

        if claims.get("email_verified").and_then(|value| value.as_bool()) != Some(true) {
            return None;
        }

        let email = claims.get("email")?.as_str()?.trim();
        plausible_email(email).then(|| email.to_string())
    }
}

fn plausible_email(value: &str) -> bool {
    value.len() >= 3
        && value.len() <= 254
        && value.contains('@')
        && !value.contains(char::is_whitespace)
        && !value.contains(char::is_control)
        && !value.contains(',')
}

/// HTTP-Client für Token-Austausch, Erneuerung und Widerruf.
///
/// Der Code-Austausch läuft ausschließlich hier in der nativen Schicht.
#[derive(Clone)]
pub struct TokenClient {
    http: reqwest::Client,
    token_uri: String,
    revoke_uri: String,
}

impl fmt::Debug for TokenClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenClient")
            .field("token_uri", &self.token_uri)
            .field("revoke_uri", &self.revoke_uri)
            .finish()
    }
}

impl TokenClient {
    pub fn for_config(http: reqwest::Client, config: &ClientConfig) -> AppResult<Self> {
        let revoke_uri = revoke_uri_for(&config.token_uri)?;
        Ok(Self {
            http,
            token_uri: config.token_uri.clone(),
            revoke_uri,
        })
    }

    #[cfg(test)]
    pub fn with_endpoints(http: reqwest::Client, token_uri: String, revoke_uri: String) -> Self {
        Self {
            http,
            token_uri,
            revoke_uri,
        }
    }

    pub async fn exchange_code(
        &self,
        config: &ClientConfig,
        code: &str,
        verifier: &str,
        redirect_uri: &str,
    ) -> AppResult<TokenResponse> {
        let mut params = vec![
            ("grant_type", "authorization_code".to_string()),
            ("code", code.to_string()),
            ("client_id", config.client_id.clone()),
            ("redirect_uri", redirect_uri.to_string()),
            ("code_verifier", verifier.to_string()),
        ];
        if let Some(secret) = &config.client_secret {
            params.push(("client_secret", secret.clone()));
        }

        match self.post_token(&params).await {
            Err(error) if error.is("needs_reauth") => Err(invalid_code()),
            result => result,
        }
    }

    pub async fn refresh(
        &self,
        config: &ClientConfig,
        refresh_token: &str,
    ) -> AppResult<TokenResponse> {
        let mut params = vec![
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", refresh_token.to_string()),
            ("client_id", config.client_id.clone()),
        ];
        if let Some(secret) = &config.client_secret {
            params.push(("client_secret", secret.clone()));
        }

        self.post_token(&params).await
    }

    /// Widerruft einen Token bei Google. Google antwortet auch für bereits
    /// ungültige Tokens mit 200.
    pub async fn revoke(&self, token: &str) -> AppResult<()> {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("token", token)
            .finish();

        let response = self
            .http
            .post(&self.revoke_uri)
            .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(reqwest::header::ACCEPT, "application/json")
            .body(body)
            .send()
            .await
            .map_err(|_| network())?;

        if response.status().is_success() {
            Ok(())
        } else {
            Err(api_error())
        }
    }

    async fn post_token(&self, params: &[(&str, String)]) -> AppResult<TokenResponse> {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(params.iter().map(|(key, value)| (*key, value.as_str())))
            .finish();

        let response = self
            .http
            .post(&self.token_uri)
            .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(reqwest::header::ACCEPT, "application/json")
            .body(body)
            .send()
            .await
            .map_err(|_| network())?;

        let status = response.status();
        let text = response.text().await.map_err(|_| network())?;

        if !status.is_success() {
            return Err(map_token_error(status.as_u16(), &text));
        }

        let parsed: TokenResponse =
            serde_json::from_str(&text).map_err(|_| invalid_response())?;

        if parsed.access_token.is_empty() {
            return Err(invalid_response());
        }

        Ok(parsed)
    }
}

fn map_token_error(status: u16, body: &str) -> ErrorDto {
    let code = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(|error| error.as_str())
                .map(str::to_string)
        });

    match code.as_deref() {
        Some("invalid_grant") => needs_reauth(),
        Some("invalid_client") | Some("unauthorized_client") | Some("invalid_request") => {
            invalid_config()
        }
        Some("access_denied") => consent_denied(),
        Some("invalid_scope") => forbidden_error(),
        Some(_) => api_error(),
        None if status == 429 => rate_limited(),
        None if status >= 500 => api_error(),
        None => api_error(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockResponse, MockServer};
    use tauri::async_runtime::block_on;

    fn http() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap()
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

    fn client_for(base: &str) -> TokenClient {
        TokenClient::with_endpoints(http(), format!("{base}/token"), format!("{base}/revoke"))
    }

    fn success_body() -> String {
        r#"{"access_token":"access-1","expires_in":3599,"refresh_token":"refresh-1","scope":"https://www.googleapis.com/auth/tasks","token_type":"Bearer"}"#.to_string()
    }

    #[test]
    fn exchange_sends_pkce_and_redirect_uri() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let tokens = block_on(client.exchange_code(
            &config,
            "auth-code",
            "verifier-123",
            "http://127.0.0.1:5000/oauth2/callback",
        ))
        .unwrap();

        assert_eq!(tokens.access_token, "access-1");
        assert_eq!(tokens.refresh_token.as_deref(), Some("refresh-1"));
        assert!(tokens.has_scope(crate::oauth::flow::TASKS_SCOPE));

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/token");
        assert!(request.body.contains("grant_type=authorization_code"));
        assert!(request.body.contains("code=auth-code"));
        assert!(request.body.contains("code_verifier=verifier-123"));
        assert!(request
            .body
            .contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Foauth2%2Fcallback"));
        assert!(request.body.contains("client_id=123456789012-test.apps.googleusercontent.com"));
        assert!(request.body.contains("client_secret=secret-value"));
    }

    #[test]
    fn exchange_omits_missing_client_secret() {
        let server = MockServer::start(vec![MockResponse::json(200, &success_body())]);
        let client = client_for(&server.base_url());
        let mut config = config(&server.base_url());
        config.client_secret = None;

        block_on(client.exchange_code(&config, "code", "verifier", "http://127.0.0.1:1/cb"))
            .unwrap();

        let request = server.last_request().unwrap();
        assert!(!request.body.contains("client_secret"));
    }

    #[test]
    fn invalid_grant_at_exchange_asks_for_a_new_code() {
        let server = MockServer::start(vec![MockResponse::json(
            400,
            r#"{"error":"invalid_grant","error_description":"Bad Request"}"#,
        )]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let error = block_on(client.exchange_code(&config, "code", "verifier", "http://127.0.0.1:1/cb"))
            .unwrap_err();

        assert!(error.is("invalid_code"));
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(!serialized.contains("Bad Request"));
    }

    #[test]
    fn invalid_client_maps_to_config_error() {
        let server = MockServer::start(vec![MockResponse::json(
            401,
            r#"{"error":"invalid_client"}"#,
        )]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let error = block_on(client.exchange_code(&config, "code", "verifier", "http://127.0.0.1:1/cb"))
            .unwrap_err();

        assert!(error.is("invalid_config"));
    }

    #[test]
    fn broken_body_is_reported_as_invalid_response() {
        let server = MockServer::start(vec![MockResponse::json(200, "not-json")]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let error = block_on(client.exchange_code(&config, "code", "verifier", "http://127.0.0.1:1/cb"))
            .unwrap_err();

        assert!(error.is("invalid_response"));
    }

    #[test]
    fn empty_access_token_is_rejected() {
        let server = MockServer::start(vec![MockResponse::json(200, r#"{"access_token":""}"#)]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let error = block_on(client.exchange_code(&config, "code", "verifier", "http://127.0.0.1:1/cb"))
            .unwrap_err();

        assert!(error.is("invalid_response"));
    }

    #[test]
    fn refresh_sends_refresh_grant() {
        let server = MockServer::start(vec![MockResponse::json(
            200,
            r#"{"access_token":"access-2","expires_in":3599}"#,
        )]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let tokens = block_on(client.refresh(&config, "refresh-1")).unwrap();
        assert_eq!(tokens.access_token, "access-2");
        assert!(tokens.refresh_token.is_none());

        let request = server.last_request().unwrap();
        assert!(request.body.contains("grant_type=refresh_token"));
        assert!(request.body.contains("refresh_token=refresh-1"));
    }

    #[test]
    fn refresh_detects_revoked_grant() {
        let server = MockServer::start(vec![MockResponse::json(
            400,
            r#"{"error":"invalid_grant"}"#,
        )]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let error = block_on(client.refresh(&config, "refresh-1")).unwrap_err();
        assert!(error.is("needs_reauth"));
    }

    #[test]
    fn revoke_posts_token_and_accepts_200() {
        let server = MockServer::start(vec![MockResponse::json(200, "{}")]);
        let client = client_for(&server.base_url());

        block_on(client.revoke("refresh-1")).unwrap();

        let request = server.last_request().unwrap();
        assert_eq!(request.path, "/revoke");
        assert!(request.body.contains("token=refresh-1"));
    }

    #[test]
    fn network_failure_is_reported() {
        let client = TokenClient::with_endpoints(
            http(),
            "http://127.0.0.1:1/token".to_string(),
            "http://127.0.0.1:1/revoke".to_string(),
        );
        let config = ClientConfig {
            client_id: "123456789012-test.apps.googleusercontent.com".to_string(),
            client_secret: None,
            project_id: None,
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_uri: "http://127.0.0.1:1/token".to_string(),
        };

        let error = block_on(client.exchange_code(&config, "code", "verifier", "http://127.0.0.1:1/cb"))
            .unwrap_err();

        assert!(error.is("network"));
    }

    #[test]
    fn debug_output_hides_tokens() {
        let tokens = TokenResponse {
            token_type: Some("Bearer".to_string()),
            access_token: "access-value".to_string(),
            expires_in: Some(3599),
            refresh_token: Some("refresh-value".to_string()),
            scope: Some(crate::oauth::flow::TASKS_SCOPE.to_string()),
            id_token: Some(id_token(r#"{"email":"person@example.invalid","email_verified":true}"#)),
        };

        let debug = format!("{tokens:?}");
        assert!(!debug.contains("access-value"));
        assert!(!debug.contains("refresh-value"));
        assert!(!debug.contains("person@example.invalid"));
        assert!(debug.contains("[vertraulich]"));
    }

    fn id_token(claims: &str) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(claims.as_bytes());
        format!("{header}.{payload}.signature")
    }

    #[test]
    fn reads_verified_address_from_id_token() {
        let tokens = TokenResponse {
            token_type: None,
            access_token: "access".to_string(),
            expires_in: None,
            refresh_token: None,
            scope: None,
            id_token: Some(id_token(
                r#"{"email":"person@example.invalid","email_verified":true}"#,
            )),
        };

        assert_eq!(tokens.account_email().as_deref(), Some("person@example.invalid"));
    }

    #[test]
    fn rejects_unverified_or_broken_id_tokens() {
        let base = |id_token: Option<String>| TokenResponse {
            token_type: None,
            access_token: "access".to_string(),
            expires_in: None,
            refresh_token: None,
            scope: None,
            id_token,
        };

        assert!(base(None).account_email().is_none());
        assert!(base(Some("kein-token".to_string())).account_email().is_none());
        assert!(base(Some(id_token(
            r#"{"email":"person@example.invalid","email_verified":false}"#,
        )))
        .account_email()
        .is_none());
        assert!(base(Some(id_token(r#"{"email":"kein-at-zeichen","email_verified":true}"#)))
            .account_email()
            .is_none());
        assert!(base(Some(id_token(r#"{"email_verified":true}"#)))
            .account_email()
            .is_none());
    }

    #[test]
    fn access_denied_at_exchange_maps_to_consent_denied() {
        let server = MockServer::start(vec![MockResponse::json(
            400,
            r#"{"error":"access_denied","error_description":"User denied access"}"#,
        )]);
        let client = client_for(&server.base_url());
        let config = config(&server.base_url());

        let error = block_on(client.exchange_code(
            &config,
            "auth-code",
            "verifier-123",
            "http://127.0.0.1:5000/oauth2/callback",
        ))
        .unwrap_err();

        assert!(error.is("consent_denied"));
        assert_eq!(server.requests().len(), 1);
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(!serialized.contains("access_denied"));
        assert!(!serialized.contains("User denied access"));
    }
}
