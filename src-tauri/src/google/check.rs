//! Echte Testaufrufe für alle Dienste. Der Einrichtungsassistent meldet sich
//! erst als fertig, wenn jeder Dienst antwortet.

use crate::google::get_raw;
use crate::state::AppState;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCheck {
    pub id: String,
    pub ok: bool,
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

struct Service {
    id: &'static str,
    api: &'static str,
}

const GMAIL: Service = Service {
    id: "gmail",
    api: "Gmail API",
};
const CALENDAR: Service = Service {
    id: "calendar",
    api: "Google Calendar API",
};
const TASKS: Service = Service {
    id: "tasks",
    api: "Google Tasks API",
};
const DRIVE: Service = Service {
    id: "drive",
    api: "Google Drive API",
};
const DOCS: Service = Service {
    id: "docs",
    api: "Google Docs API",
};

/// Prüft alle fünf Dienste mit einem echten Aufruf. Gibt für jeden Dienst ein
/// Ergebnis zurück, auch wenn einzelne Aufrufe fehlschlagen.
pub async fn run(state: &AppState) -> Vec<ServiceCheck> {
    let mut checks = Vec::with_capacity(5);

    let gmail_url = format!("{}/users/me/profile", state.gmail_base());
    checks.push(probe(state, &GMAIL, &gmail_url, false).await);

    let calendar_url = format!(
        "{}/users/me/calendarList?maxResults=1",
        state.calendar_base()
    );
    checks.push(probe(state, &CALENDAR, &calendar_url, false).await);

    let tasks_url = format!(
        "{}/users/@me/lists?maxResults=1",
        state.tasks_base_url()
    );
    checks.push(probe(state, &TASKS, &tasks_url, false).await);

    let drive_url = format!(
        "{}/files?pageSize=1&fields=files(id)",
        state.drive_base()
    );
    checks.push(probe(state, &DRIVE, &drive_url, false).await);

    // Ein Dokument mit fester Kennung prüft die Docs-API. Ein 404 bedeutet:
    // Die API ist aktiv und der Zugriff erlaubt, nur das Testdokument gibt es
    // nicht. 403 zeigt eine fehlende Freigabe oder eine nicht aktivierte API.
    let docs_url = format!("{}/documents/gotama-setup-check", state.docs_base());
    checks.push(probe(state, &DOCS, &docs_url, true).await);

    checks
}

async fn probe(
    state: &AppState,
    service: &Service,
    url: &str,
    not_found_is_ok: bool,
) -> ServiceCheck {
    match get_raw(state, url).await {
        Ok((status, body)) => {
            if (200..=299).contains(&status) || (not_found_is_ok && status == 404) {
                ServiceCheck {
                    id: service.id.to_string(),
                    ok: true,
                    code: None,
                    params: None,
                }
            } else {
                failure(service, status, &body)
            }
        }
        Err(error) => ServiceCheck {
            id: service.id.to_string(),
            ok: false,
            code: Some(error.code),
            params: error.params,
        },
    }
}

fn failure(service: &Service, status: u16, body: &str) -> ServiceCheck {
    let (code, params) = classify(service, status, body);
    ServiceCheck {
        id: service.id.to_string(),
        ok: false,
        code: Some(code.to_string()),
        params: Some(params),
    }
}

fn classify(service: &Service, status: u16, body: &str) -> (&'static str, Value) {
    let info = parse_error(body);

    let disabled = status == 403
        && (info.contains("service_disabled")
            || info.contains("has not been used in project")
            || info.contains("is disabled")
            || info.contains("accessnotconfigured"));

    if disabled {
        return (
            "check_service_disabled",
            json!({ "service": service.id, "api": service.api }),
        );
    }

    if status == 401 {
        return ("check_reauth", json!({}));
    }

    if status == 403 {
        if info.contains("insufficient")
            || info.contains("access_token_scope_insufficient")
            || info.contains("scope")
        {
            return ("check_scope_forbidden", json!({ "service": service.id }));
        }
        return (
            "check_forbidden",
            json!({ "service": service.id, "api": service.api }),
        );
    }

    if status == 429 {
        return ("check_rate_limited", json!({ "service": service.id }));
    }

    if status >= 500 {
        return (
            "check_server_error",
            json!({ "service": service.id, "status": status }),
        );
    }

    (
        "check_api_error",
        json!({ "service": service.id, "status": status }),
    )
}

/// Liest nur Status, Grund und Meldung aus der Fehlerantwort, nie Tokens.
fn parse_error(body: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return String::new();
    };
    let Some(error) = value.get("error") else {
        return String::new();
    };

    let mut parts: Vec<String> = Vec::new();
    for key in ["status", "reason", "message"] {
        if let Some(text) = error.get(key).and_then(|entry| entry.as_str()) {
            parts.push(text.to_string());
        }
    }
    if let Some(details) = error.get("details").and_then(|entry| entry.as_array()) {
        for detail in details {
            if let Some(reason) = detail.get("reason").and_then(|entry| entry.as_str()) {
                parts.push(reason.to_string());
            }
        }
    }
    if let Some(errors) = error.get("errors").and_then(|entry| entry.as_array()) {
        for entry in errors {
            if let Some(reason) = entry.get("reason").and_then(|value| value.as_str()) {
                parts.push(reason.to_string());
            }
        }
    }

    parts.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_api_names_service_and_api() {
        let body = r#"{"error":{"code":403,"message":"Gmail API has not been used in project 123 before or it is disabled.","status":"PERMISSION_DENIED","details":[{"reason":"SERVICE_DISABLED"}]}}"#;
        let (code, params) = classify(&GMAIL, 403, body);
        assert_eq!(code, "check_service_disabled");
        assert_eq!(params["service"], "gmail");
        assert_eq!(params["api"], "Gmail API");
    }

    #[test]
    fn missing_scope_asks_for_consent() {
        let body = r#"{"error":{"code":403,"message":"Request had insufficient authentication scopes.","status":"PERMISSION_DENIED","details":[{"reason":"ACCESS_TOKEN_SCOPE_INSUFFICIENT"}]}}"#;
        let (code, params) = classify(&CALENDAR, 403, body);
        assert_eq!(code, "check_scope_forbidden");
        assert_eq!(params["service"], "calendar");
        assert!(!params.to_string().contains("scope"));
    }

    #[test]
    fn unknown_403_names_the_service() {
        let body = r#"{"error":{"code":403,"message":"Forbidden"}}"#;
        let (code, params) = classify(&DRIVE, 403, body);
        assert_eq!(code, "check_forbidden");
        assert_eq!(params["service"], "drive");
        assert_eq!(params["api"], "Google Drive API");
    }

    #[test]
    fn server_errors_are_reported_with_service() {
        let (code, params) = classify(&DOCS, 503, "{}");
        assert_eq!(code, "check_server_error");
        assert_eq!(params["service"], "docs");
        assert_eq!(params["status"], 503);
    }

}
