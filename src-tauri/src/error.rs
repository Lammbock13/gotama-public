use serde::Serialize;
use serde_json::Value;

/// Fehler, die die native Schicht an die Oberfläche gibt.
///
/// Die Struktur enthält bewusst nur eine feste Kennung und strukturierte
/// Werte. Antworten von Google, Stacktraces und Anmeldedaten werden niemals
/// durchgereicht. Die Oberfläche übersetzt die Kennung in die aktive Sprache.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorDto {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl ErrorDto {
    pub fn new(code: &str) -> Self {
        Self {
            code: code.to_string(),
            params: None,
        }
    }

    pub fn with_params(code: &str, params: Value) -> Self {
        Self {
            code: code.to_string(),
            params: Some(params),
        }
    }

    pub fn is(&self, code: &str) -> bool {
        self.code == code
    }
}

impl std::fmt::Display for ErrorDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.code)?;
        if let Some(params) = &self.params {
            write!(formatter, " {params}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ErrorDto {}

pub type AppResult<T> = Result<T, ErrorDto>;

pub fn not_configured() -> ErrorDto {
    ErrorDto::new("not_configured")
}

pub fn not_connected() -> ErrorDto {
    ErrorDto::new("not_connected")
}

pub fn storage_unavailable() -> ErrorDto {
    ErrorDto::new("storage_unavailable")
}

pub fn needs_reauth() -> ErrorDto {
    ErrorDto::new("needs_reauth")
}

pub fn forbidden() -> ErrorDto {
    ErrorDto::new("forbidden")
}

pub fn not_found() -> ErrorDto {
    ErrorDto::new("not_found")
}

pub fn rate_limited() -> ErrorDto {
    ErrorDto::new("rate_limited")
}

pub fn network() -> ErrorDto {
    ErrorDto::new("network")
}

pub fn api_error() -> ErrorDto {
    ErrorDto::new("api_error")
}

pub fn invalid_response() -> ErrorDto {
    ErrorDto::new("invalid_response")
}

pub fn invalid_config() -> ErrorDto {
    ErrorDto::new("invalid_config")
}

pub fn timeout() -> ErrorDto {
    ErrorDto::new("timeout")
}

pub fn consent_denied() -> ErrorDto {
    ErrorDto::new("consent_denied")
}

pub fn state_mismatch() -> ErrorDto {
    ErrorDto::new("state_mismatch")
}

pub fn cancelled() -> ErrorDto {
    ErrorDto::new("cancelled")
}

pub fn invalid_code() -> ErrorDto {
    ErrorDto::new("invalid_code")
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_stable_codes_and_structured_params() {
        let all = [
            not_configured(),
            not_connected(),
            storage_unavailable(),
            needs_reauth(),
            forbidden(),
            not_found(),
            rate_limited(),
            network(),
            api_error(),
            invalid_response(),
            invalid_config(),
            timeout(),
            consent_denied(),
            state_mismatch(),
            cancelled(),
            invalid_code(),
            ErrorDto::new("internal"),
        ];

        for error in all {
            assert!(!error.code.is_empty());
            assert!(error
                .code
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch == '_'));
            assert!(error.params.is_none());
            let serialized = serde_json::to_string(&error).unwrap();
            assert!(serialized.contains("\"code\""));
            assert!(!serialized.contains("params"));
            for needle in ["access_token", "refresh_token", "client_secret", "bearer"] {
                assert!(!serialized.to_lowercase().contains(needle));
            }
        }

        let with_params = ErrorDto::with_params(
            "check_service_disabled",
            serde_json::json!({ "service": "gmail" }),
        );
        assert!(with_params.is("check_service_disabled"));
        let serialized = serde_json::to_string(&with_params).unwrap();
        assert!(serialized.contains("\"service\":\"gmail\""));
    }
}
