use crate::error::{
    api_error, forbidden, invalid_response, needs_reauth, network, not_found, rate_limited,
    AppResult, ErrorDto,
};
use crate::state::AppState;
use serde::de::DeserializeOwned;

pub mod calendar;
pub mod check;
pub mod docs;
pub mod drive;
pub mod gmail;
pub mod office;
pub mod tasks;

pub const DOCS_BASE: &str = "https://docs.googleapis.com/v1";

/// Kodiert einen Pfadabschnitt, damit IDs niemals Pfad oder Abfrage verändern.
pub(crate) fn encode_segment(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

/// Führt einen GET-Aufruf mit Bearer-Token aus. Bei 401 wird genau einmal mit
/// erneuertem Token versucht. Der Status und der Rumpf gehen unverändert an
/// den Aufrufer, damit die Dienstprüfung die Ursache auswerten kann.
pub(crate) async fn get_raw(state: &AppState, url: &str) -> AppResult<(u16, String)> {
    let response = send(state, reqwest::Method::GET, url, None).await?;
    let status = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    Ok((status, body))
}

pub(crate) async fn get_json<T: DeserializeOwned>(state: &AppState, url: &str) -> AppResult<T> {
    let (status, body) = get_raw(state, url).await?;
    ensure_success(status)?;
    serde_json::from_str::<T>(&body).map_err(|_| invalid_response())
}

pub(crate) async fn get_bytes(state: &AppState, url: &str) -> AppResult<Vec<u8>> {
    let response = send(state, reqwest::Method::GET, url, None).await?;
    let status = response.status().as_u16();
    ensure_success(status)?;
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|_| network())
}

pub(crate) async fn get_text(state: &AppState, url: &str) -> AppResult<String> {
    let bytes = get_bytes(state, url).await?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub(crate) async fn send_json<T: DeserializeOwned>(
    state: &AppState,
    method: reqwest::Method,
    url: &str,
    body: serde_json::Value,
) -> AppResult<T> {
    let response = send(state, method, url, Some(body)).await?;
    let status = response.status().as_u16();
    ensure_success(status)?;
    response.json::<T>().await.map_err(|_| invalid_response())
}

pub(crate) async fn send_no_content(
    state: &AppState,
    method: reqwest::Method,
    url: &str,
    body: Option<serde_json::Value>,
) -> AppResult<()> {
    let response = send(state, method, url, body).await?;
    ensure_success(response.status().as_u16())
}

async fn send(
    state: &AppState,
    method: reqwest::Method,
    url: &str,
    body: Option<serde_json::Value>,
) -> AppResult<reqwest::Response> {
    for attempt in 0..2 {
        let token = state.access_token(attempt == 1).await?;
        let mut request = state.http().request(method.clone(), url).bearer_auth(token);

        if let Some(body) = &body {
            request = request.json(body);
        }

        let response = request.send().await.map_err(|_| network())?;
        if response.status().as_u16() == 401 && attempt == 0 {
            continue;
        }
        return Ok(response);
    }

    Err(needs_reauth())
}

pub(crate) fn ensure_success(status: u16) -> AppResult<()> {
    if (200..=299).contains(&status) {
        Ok(())
    } else {
        Err(map_status(status))
    }
}

fn map_status(status: u16) -> ErrorDto {
    match status {
        401 => needs_reauth(),
        403 => forbidden(),
        404 => not_found(),
        429 => rate_limited(),
        _ => api_error(),
    }
}

/// Prüft einen einfachen RFC-3339-Zeitstempel für Kalenderabfragen.
pub(crate) fn valid_timestamp(value: &str) -> bool {
    let trimmed = value.trim();
    (10..=40).contains(&trimmed.len())
        && trimmed.chars().all(|ch| {
            ch.is_ascii_digit() || matches!(ch, '-' | ':' | '.' | '+' | 'T' | 'Z')
        })
}
