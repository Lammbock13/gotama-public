//! Gmail: Postfach, Nachricht lesen, Aktionen, Senden und Anhänge.

use crate::error::{AppResult, ErrorDto};
use crate::google::{encode_segment, get_json, send_json, send_no_content};
use crate::state::AppState;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::{alphabet, Engine};
use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};

pub const GMAIL_BASE: &str = "https://gmail.googleapis.com/gmail/v1";
const GMAIL_LIMIT: usize = 8;
const PAGE_SIZE: usize = 25;
const MAX_BODY_CHARS: usize = 200_000;
const MAX_ATTACHMENT_BYTES: usize = 15 * 1024 * 1024;
/// Höchstens so viele Metadaten-Abrufe laufen gleichzeitig.
const METADATA_CONCURRENCY: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailMessage {
    pub id: String,
    pub thread_id: String,
    pub subject: String,
    pub from: String,
    pub from_email: String,
    pub to: String,
    pub date: String,
    pub snippet: String,
    pub unread: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailListResult {
    pub messages: Vec<MailMessage>,
    pub next_page_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailAttachment {
    pub id: String,
    pub filename: String,
    pub mime_type: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailDetail {
    pub id: String,
    pub thread_id: String,
    pub subject: String,
    pub from: String,
    pub from_email: String,
    pub to: String,
    pub cc: String,
    pub date: String,
    pub body_text: String,
    pub unread: bool,
    pub attachments: Vec<GmailAttachment>,
    pub message_id_header: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailSendResult {
    pub id: String,
    pub thread_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailAttachmentData {
    pub data_base64: String,
}

#[derive(Debug, Deserialize)]
struct GmailList {
    #[serde(default)]
    messages: Vec<GmailRef>,
    #[serde(default, rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GmailRef {
    id: String,
    #[serde(default, rename = "threadId")]
    thread_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GmailMessage {
    id: String,
    #[serde(default, rename = "threadId")]
    thread_id: Option<String>,
    #[serde(default, rename = "labelIds")]
    label_ids: Vec<String>,
    #[serde(default)]
    snippet: String,
    #[serde(default)]
    payload: GmailPayload,
}

#[derive(Debug, Default, Deserialize)]
struct GmailPayload {
    #[serde(default, rename = "mimeType")]
    mime_type: String,
    #[serde(default)]
    filename: String,
    #[serde(default)]
    headers: Vec<GmailHeader>,
    #[serde(default)]
    body: GmailBody,
    #[serde(default)]
    parts: Vec<GmailPayload>,
}

#[derive(Debug, Default, Deserialize)]
struct GmailBody {
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    data: Option<String>,
    #[serde(default, rename = "attachmentId")]
    attachment_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GmailHeader {
    #[serde(default)]
    name: String,
    #[serde(default)]
    value: String,
}

#[derive(Debug, Deserialize)]
struct GmailSent {
    #[serde(default)]
    id: String,
    #[serde(default, rename = "threadId")]
    thread_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawAttachment {
    #[serde(default)]
    data: Option<String>,
}

/// Lädt Metadaten mehrerer Nachrichten begrenzt parallel und behält die
/// Reihenfolge der Liste bei.
async fn fetch_summaries(
    state: &AppState,
    entries: Vec<GmailRef>,
    metadata_headers: &'static str,
) -> AppResult<Vec<MailMessage>> {
    let mut results: Vec<(usize, AppResult<Option<MailMessage>>)> =
        stream::iter(entries.into_iter().enumerate())
            .map(|(index, entry)| async move {
                if !valid_message_id(&entry.id) {
                    return (index, Ok(None));
                }
                let url = format!(
                    "{}/users/me/messages/{}?format=metadata{}",
                    state.gmail_base(),
                    encode_segment(&entry.id),
                    metadata_headers
                );
                match get_json::<GmailMessage>(state, &url).await {
                    Ok(message) => (index, Ok(Some(summary(&message, &entry)))),
                    Err(error) => (index, Err(error)),
                }
            })
            .buffer_unordered(METADATA_CONCURRENCY)
            .collect()
            .await;

    results.sort_by_key(|(index, _)| *index);
    let mut mail = Vec::new();
    for (_, result) in results {
        if let Some(message) = result? {
            mail.push(message);
        }
    }
    Ok(mail)
}

/// Kompakte Liste für die Suche und die Dienstprüfung (unverändert).
pub async fn messages(state: &AppState) -> AppResult<Vec<MailMessage>> {
    let url = format!(
        "{}/users/me/messages?maxResults={GMAIL_LIMIT}&labelIds=INBOX",
        state.gmail_base()
    );
    let list: GmailList = get_json(state, &url).await?;

    fetch_summaries(
        state,
        list.messages,
        "&metadataHeaders=Subject&metadataHeaders=From&metadataHeaders=Date",
    )
    .await
}

/// Postfach-Liste mit Ordner, Filter, Suche und Seiten.
pub async fn list(
    state: &AppState,
    folder: Option<&str>,
    unread_only: bool,
    query: Option<&str>,
    page_token: Option<&str>,
) -> AppResult<GmailListResult> {
    let folder_query = folder_query(folder.unwrap_or("inbox"));
    let mut parts = vec![format!("({folder_query})")];
    if unread_only {
        parts.push("is:unread".to_string());
    }
    if let Some(query) = query.map(str::trim).filter(|value| !value.is_empty()) {
        if query.chars().count() > 300 {
            return Err(ErrorDto::new("query_invalid"));
        }
        parts.push(query.to_string());
    }

    let query = {
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        serializer.append_pair("maxResults", &PAGE_SIZE.to_string());
        serializer.append_pair("q", &parts.join(" "));
        if let Some(token) = page_token.map(str::trim).filter(|value| !value.is_empty()) {
            if token.len() > 1000 || token.chars().any(char::is_control) {
                return Err(ErrorDto::new("query_invalid"));
            }
            serializer.append_pair("pageToken", token);
        }
        serializer.finish()
    };
    let url = format!("{}/users/me/messages?{query}", state.gmail_base());
    let list: GmailList = get_json(state, &url).await?;
    let messages_out = fetch_summaries(
        state,
        list.messages,
        "&metadataHeaders=From&metadataHeaders=To&metadataHeaders=Subject&metadataHeaders=Date",
    )
    .await?;

    Ok(GmailListResult {
        messages: messages_out,
        next_page_token: list.next_page_token.filter(|token| !token.is_empty()),
    })
}

/// Liest eine Nachricht vollständig als reinen Text mit Anhangsliste.
pub async fn get(state: &AppState, message_id: &str) -> AppResult<GmailDetail> {
    if !valid_message_id(message_id) {
        return Err(ErrorDto::new("not_found"));
    }
    let url = format!(
        "{}/users/me/messages/{}?format=full",
        state.gmail_base(),
        encode_segment(message_id)
    );
    let message: GmailMessage = get_json(state, &url).await?;

    let mut plain = Vec::new();
    let mut html = Vec::new();
    let mut attachments = Vec::new();
    collect_parts(&message.payload, &mut plain, &mut html, &mut attachments);

    let mut body_text = plain
        .into_iter()
        .map(|text| text.trim_end().to_string())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if body_text.trim().is_empty() && !html.is_empty() {
        body_text = html_to_text(&html.join("\n"));
    }
    if body_text.trim().is_empty() {
        body_text = message.snippet.clone();
    }
    body_text = body_text.chars().take(MAX_BODY_CHARS).collect();

    let from = header(&message.payload.headers, "From");
    let unread = message.label_ids.iter().any(|label| label == "UNREAD");

    Ok(GmailDetail {
        id: message.id,
        thread_id: message.thread_id.unwrap_or_default(),
        subject: header(&message.payload.headers, "Subject"),
        from_email: extract_email(&from),
        from,
        to: header(&message.payload.headers, "To"),
        cc: header(&message.payload.headers, "Cc"),
        date: header(&message.payload.headers, "Date"),
        body_text,
        unread,
        attachments,
        message_id_header: header(&message.payload.headers, "Message-ID"),
    })
}

fn validate_labels(add_labels: &[String], remove_labels: &[String]) -> AppResult<()> {
    for label in add_labels.iter().chain(remove_labels.iter()) {
        if label.is_empty()
            || label.len() > 64
            || !label
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        {
            return Err(ErrorDto::new("mail_action_invalid"));
        }
    }
    Ok(())
}

fn validate_batch_ids(message_ids: &[String]) -> AppResult<()> {
    if message_ids.is_empty() || message_ids.len() > 100 {
        return Err(ErrorDto::new("mail_action_invalid"));
    }
    for id in message_ids {
        if !valid_message_id(id) {
            return Err(ErrorDto::new("not_found"));
        }
    }
    Ok(())
}

/// Setzt oder entfernt System-Labels, zum Beispiel Gelesen/Ungelesen oder Posteingang.
pub async fn modify(
    state: &AppState,
    message_id: &str,
    add_labels: &[String],
    remove_labels: &[String],
) -> AppResult<()> {
    if !valid_message_id(message_id) {
        return Err(ErrorDto::new("not_found"));
    }
    validate_labels(add_labels, remove_labels)?;
    let url = format!(
        "{}/users/me/messages/{}/modify",
        state.gmail_base(),
        encode_segment(message_id)
    );
    send_no_content(
        state,
        reqwest::Method::POST,
        &url,
        Some(serde_json::json!({
            "addLabelIds": add_labels,
            "removeLabelIds": remove_labels,
        })),
    )
    .await
}

pub async fn trash(state: &AppState, message_id: &str) -> AppResult<()> {
    if !valid_message_id(message_id) {
        return Err(ErrorDto::new("not_found"));
    }
    let url = format!(
        "{}/users/me/messages/{}/trash",
        state.gmail_base(),
        encode_segment(message_id)
    );
    send_no_content(state, reqwest::Method::POST, &url, None).await
}

pub async fn untrash(state: &AppState, message_id: &str) -> AppResult<()> {
    if !valid_message_id(message_id) {
        return Err(ErrorDto::new("not_found"));
    }
    let url = format!(
        "{}/users/me/messages/{}/untrash",
        state.gmail_base(),
        encode_segment(message_id)
    );
    send_no_content(state, reqwest::Method::POST, &url, None).await
}

/// Setzt oder entfernt Labels für mehrere Nachrichten in einem Aufruf
/// (Gmail `messages.batchModify`).
pub async fn batch_modify(
    state: &AppState,
    message_ids: &[String],
    add_labels: &[String],
    remove_labels: &[String],
) -> AppResult<()> {
    validate_batch_ids(message_ids)?;
    validate_labels(add_labels, remove_labels)?;
    if add_labels.is_empty() && remove_labels.is_empty() {
        return Ok(());
    }
    let url = format!("{}/users/me/messages/batchModify", state.gmail_base());
    send_no_content(
        state,
        reqwest::Method::POST,
        &url,
        Some(serde_json::json!({
            "ids": message_ids,
            "addLabelIds": add_labels,
            "removeLabelIds": remove_labels,
        })),
    )
    .await
}

/// Verschiebt mehrere Nachrichten in den Papierkorb. Gmail hat dafür keinen
/// Batch-Endpunkt; die Aufrufe laufen nacheinander.
pub async fn batch_trash(state: &AppState, message_ids: &[String]) -> AppResult<()> {
    validate_batch_ids(message_ids)?;
    for id in message_ids {
        trash(state, id).await?;
    }
    Ok(())
}

/// Holt mehrere Nachrichten aus dem Papierkorb zurück.
pub async fn batch_untrash(state: &AppState, message_ids: &[String]) -> AppResult<()> {
    validate_batch_ids(message_ids)?;
    for id in message_ids {
        untrash(state, id).await?;
    }
    Ok(())
}

/// Validiert die Eingaben und sendet eine reine Textnachricht.
pub async fn send(
    state: &AppState,
    to: &str,
    cc: Option<&str>,
    subject: &str,
    body: &str,
    thread_id: Option<&str>,
    in_reply_to: Option<&str>,
    references: Option<&str>,
) -> AppResult<GmailSendResult> {
    let to = normalize_addresses(to, true)?;
    let cc = match cc {
        Some(value) if !value.trim().is_empty() => Some(normalize_addresses(value, false)?),
        _ => None,
    };
    if subject.chars().count() > 500 || subject.chars().any(char::is_control) {
        return Err(ErrorDto::new("mail_subject_invalid"));
    }
    if body.chars().count() > MAX_BODY_CHARS {
        return Err(ErrorDto::new("mail_body_too_long"));
    }

    let mut raw = String::new();
    if let Some(email) = state.status().account_email {
        if validate_single_address(&email) {
            raw.push_str(&format!("From: {email}\r\n"));
        }
    }
    raw.push_str(&format!("To: {to}\r\n"));
    if let Some(cc) = &cc {
        raw.push_str(&format!("Cc: {cc}\r\n"));
    }
    raw.push_str(&format!("Subject: {}\r\n", encode_header(subject)));
    if let Some(value) = sanitize_message_id(in_reply_to) {
        raw.push_str(&format!("In-Reply-To: {value}\r\n"));
    }
    if let Some(value) = sanitize_message_id(references) {
        raw.push_str(&format!("References: {value}\r\n"));
    }
    raw.push_str("MIME-Version: 1.0\r\n");
    raw.push_str("Content-Type: text/plain; charset=UTF-8\r\n");
    raw.push_str("Content-Transfer-Encoding: base64\r\n\r\n");
    let encoded_body = base64::engine::general_purpose::STANDARD.encode(body.as_bytes());
    for chunk in encoded_body.as_bytes().chunks(76) {
        raw.push_str(std::str::from_utf8(chunk).unwrap_or_default());
        raw.push_str("\r\n");
    }

    let mut payload = serde_json::json!({
        "raw": base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw.as_bytes()),
    });
    if let Some(thread_id) = thread_id.map(str::trim).filter(|value| !value.is_empty()) {
        if !valid_message_id(thread_id) {
            return Err(ErrorDto::new("mail_action_invalid"));
        }
        payload["threadId"] = serde_json::Value::String(thread_id.to_string());
    }

    let url = format!("{}/users/me/messages/send", state.gmail_base());
    let sent: GmailSent = send_json(state, reqwest::Method::POST, &url, payload).await?;
    Ok(GmailSendResult {
        id: sent.id,
        thread_id: sent.thread_id.unwrap_or_default(),
    })
}

/// Lädt einen Anhang und liefert ihn als Standard-Base64.
pub async fn attachment(
    state: &AppState,
    message_id: &str,
    attachment_id: &str,
) -> AppResult<GmailAttachmentData> {
    if !valid_message_id(message_id)
        || attachment_id.trim().is_empty()
        || attachment_id.len() > 2000
        || attachment_id.chars().any(char::is_control)
    {
        return Err(ErrorDto::new("not_found"));
    }
    let url = format!(
        "{}/users/me/messages/{}/attachments/{}",
        state.gmail_base(),
        encode_segment(message_id),
        encode_segment(attachment_id)
    );
    let payload: RawAttachment = get_json(state, &url).await?;
    let data = payload
        .data
        .as_deref()
        .and_then(decode_base64url)
        .ok_or_else(|| ErrorDto::new("invalid_response"))?;
    if data.len() > MAX_ATTACHMENT_BYTES {
        return Err(ErrorDto::new("attachment_too_large"));
    }
    Ok(GmailAttachmentData {
        data_base64: base64::engine::general_purpose::STANDARD.encode(data),
    })
}

fn summary(message: &GmailMessage, entry: &GmailRef) -> MailMessage {
    let from = header(&message.payload.headers, "From");
    MailMessage {
        id: message.id.clone(),
        thread_id: message
            .thread_id
            .clone()
            .or_else(|| entry.thread_id.clone())
            .unwrap_or_default(),
        subject: header(&message.payload.headers, "Subject"),
        from_email: extract_email(&from),
        from,
        to: header(&message.payload.headers, "To"),
        date: header(&message.payload.headers, "Date"),
        snippet: message.snippet.clone(),
        unread: message.label_ids.iter().any(|label| label == "UNREAD"),
    }
}

fn folder_query(folder: &str) -> &'static str {
    match folder {
        "all" => "-in:trash",
        "sent" => "in:sent",
        "drafts" => "in:drafts",
        "archive" => "-in:inbox -in:sent -in:drafts -in:spam -in:trash",
        "spam" => "in:spam",
        "trash" => "in:trash",
        _ => "in:inbox",
    }
}

fn valid_message_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn header(headers: &[GmailHeader], name: &str) -> String {
    headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(|header| header.value.clone())
        .unwrap_or_default()
}

fn extract_email(value: &str) -> String {
    if let (Some(start), Some(end)) = (value.rfind('<'), value.rfind('>')) {
        if end > start + 1 {
            return value[start + 1..end].trim().to_string();
        }
    }
    value.trim().to_string()
}

fn decode_base64url(value: &str) -> Option<Vec<u8>> {
    let engine = GeneralPurpose::new(
        &alphabet::URL_SAFE,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    engine.decode(value).ok()
}

fn collect_parts(
    part: &GmailPayload,
    plain: &mut Vec<String>,
    html: &mut Vec<String>,
    attachments: &mut Vec<GmailAttachment>,
) {
    if !part.filename.is_empty() {
        if let Some(id) = &part.body.attachment_id {
            attachments.push(GmailAttachment {
                id: id.clone(),
                filename: part.filename.clone(),
                mime_type: part.mime_type.clone(),
                size: part.body.size.unwrap_or(0),
            });
        }
        return;
    }

    if let Some(data) = &part.body.data {
        if let Some(bytes) = decode_base64url(data) {
            let text = String::from_utf8_lossy(&bytes).to_string();
            if part.mime_type.eq_ignore_ascii_case("text/plain") {
                plain.push(text);
            } else if part.mime_type.eq_ignore_ascii_case("text/html") {
                html.push(text);
            }
        }
    }

    for child in &part.parts {
        collect_parts(child, plain, html, attachments);
    }
}

/// Wandelt HTML in ruhigen Klartext um; es wird nie HTML in die Oberfläche gegeben.
fn html_to_text(input: &str) -> String {
    let lower = input.to_lowercase();
    let bytes = input.as_bytes();
    let lower_bytes = lower.as_bytes();
    let mut out = String::new();
    let mut index = 0usize;
    let mut skipping: Option<&'static str> = None;

    while index < bytes.len() {
        if skipping.is_some() {
            if let Some(tag) = skipping {
                if lower_bytes[index..].starts_with(tag.as_bytes()) {
                    skipping = None;
                    index += tag.len();
                    continue;
                }
            }
            index += 1;
            continue;
        }

        if bytes[index] == b'<' {
            if lower_bytes[index..].starts_with(b"<script") {
                skipping = Some("</script>");
                index += 7;
                continue;
            }
            if lower_bytes[index..].starts_with(b"<style") {
                skipping = Some("</style>");
                index += 6;
                continue;
            }
            if let Some(relative) = bytes[index..].iter().position(|byte| *byte == b'>') {
                let tag = &lower[index + 1..index + relative];
                let tag = tag.trim_start_matches('/').split_whitespace().next().unwrap_or("");
                if matches!(tag, "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4") {
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                }
                index += relative + 1;
                continue;
            }
        }

        let Some(ch) = input[index..].chars().next() else {
            break;
        };
        out.push(ch);
        index += ch.len_utf8();
    }

    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    let lines: Vec<String> = decoded
        .lines()
        .map(|line| line.trim().to_string())
        .collect();
    let mut collapsed = Vec::new();
    for line in lines {
        if line.is_empty() && collapsed.last().map(String::is_empty).unwrap_or(false) {
            continue;
        }
        collapsed.push(line);
    }
    collapsed.join("\n").trim().to_string()
}

fn encode_header(value: &str) -> String {
    if value.is_ascii() {
        return value.to_string();
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(value.as_bytes());
    format!("=?UTF-8?B?{encoded}?=")
}

fn normalize_addresses(input: &str, required: bool) -> AppResult<String> {
    let mut addresses = Vec::new();
    for part in input.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !validate_single_address(trimmed) {
            return Err(ErrorDto::new("mail_recipient_invalid"));
        }
        addresses.push(trimmed.to_string());
    }
    if required && addresses.is_empty() {
        return Err(ErrorDto::new("mail_recipient_invalid"));
    }
    Ok(addresses.join(", "))
}

fn validate_single_address(value: &str) -> bool {
    if value.is_empty() || value.len() > 254 || value.chars().any(char::is_control) {
        return false;
    }
    if value.chars().any(|ch| ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | ':' | ';')) {
        return false;
    }
    let Some((local, domain)) = value.rsplit_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && domain.contains('.')
        && !domain.contains('@')
}

fn sanitize_message_id(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty()
        || trimmed.len() > 998
        || !trimmed.is_ascii()
        || trimmed.chars().any(char::is_control)
    {
        return None;
    }
    Some(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::client_config::ClientConfig;
    use crate::secrets::{MemoryStore, TokenStore, ACCOUNT_KEY};
    use crate::test_support::{MockResponse, MockServer};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tauri::async_runtime::block_on;

    const REFRESH_OK: &str =
        r#"{"access_token":"access-1","expires_in":3599,"token_type":"Bearer"}"#;

    fn test_state(server: &MockServer, store: Arc<MemoryStore>) -> (AppState, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "gotama-gmail-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState::with_options(
            dir.clone(),
            store,
            format!("{}/tasks", server.base_url()),
            Duration::from_secs(5),
        )
        .with_google_bases(&server.base_url());
        ClientConfig {
            client_id: "123456789012-test.apps.googleusercontent.com".to_string(),
            client_secret: None,
            project_id: None,
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_uri: format!("{}/token", server.base_url()),
        }
        .store(state.config_path())
        .unwrap();
        (state, dir)
    }

    #[test]
    fn skips_message_ids_with_path_or_query_injection() {
        let server = MockServer::start(vec![
            MockResponse::json(200, REFRESH_OK),
            MockResponse::json(
                200,
                r#"{"messages":[{"id":"msg_1-A"},{"id":"../secret"},{"id":"id?alt=json"},{"id":"id/with/slash"},{"id":"$(touch /tmp/pwned)"},{"id":"id%2F.."},{"id":"bad\nHeader: injected"}]}"#,
            ),
            MockResponse::json(
                200,
                r#"{"id":"msg_1-A","snippet":"Kurz","payload":{"headers":[{"name":"Subject","value":"<script>alert(1)</script>"},{"name":"from","value":"Absender <a@example.invalid>"},{"name":"Date","value":"Wed, 16 Dec 2026 10:00:00 +0000"}]}}"#,
            ),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let messages = block_on(messages(&state)).unwrap();

        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].id, "msg_1-A");
        assert_eq!(messages[0].subject, "<script>alert(1)</script>");
        assert_eq!(messages[0].from, "Absender <a@example.invalid>");
        assert_eq!(messages[0].date, "Wed, 16 Dec 2026 10:00:00 +0000");
        assert_eq!(messages[0].from_email, "a@example.invalid");

        let requests = server.requests();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[0].path, "/token");
        assert_eq!(
            requests[1].path,
            "/gmail/users/me/messages?maxResults=8&labelIds=INBOX"
        );
        assert_eq!(
            requests[2].path,
            "/gmail/users/me/messages/msg_1-A?format=metadata&metadataHeaders=Subject&metadataHeaders=From&metadataHeaders=Date"
        );

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn list_reads_folder_query_and_marks_unread() {
        let server = MockServer::start(vec![
            MockResponse::json(200, REFRESH_OK),
            MockResponse::json(200, r#"{"messages":[{"id":"m1"}],"nextPageToken":"p2"}"#),
            MockResponse::json(
                200,
                r#"{"id":"m1","labelIds":["INBOX","UNREAD"],"snippet":"Kurz","payload":{"headers":[{"name":"From","value":"Ada <ada@example.com>"},{"name":"To","value":"me@example.com"},{"name":"Subject","value":"Hallo"},{"name":"Date","value":"Wed, 16 Dec 2026 10:00:00 +0000"}]}}"#,
            ),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let list = block_on(list(&state, Some("inbox"), true, Some("projekt"), None)).unwrap();
        assert_eq!(list.messages.len(), 1);
        assert!(list.messages[0].unread);
        assert_eq!(list.messages[0].from_email, "ada@example.com");
        assert_eq!(list.next_page_token.as_deref(), Some("p2"));
        let path = &server.requests()[1].path;
        assert!(path.contains("q=%28in%3Ainbox%29+is%3Aunread+projekt"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn all_folder_search_excludes_trash() {
        assert_eq!(folder_query("all"), "-in:trash");
    }

    #[test]
    fn get_returns_plain_text_attachments_and_headers() {
        let body_data = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("Hallo Welt");
        let response = format!(
            r#"{{"id":"m1","threadId":"t1","labelIds":[],"payload":{{"headers":[{{"name":"Subject","value":"Test"}},{{"name":"From","value":"Ada <ada@example.com>"}},{{"name":"To","value":"me@example.com"}},{{"name":"Date","value":"Wed, 16 Dec 2026 10:00:00 +0000"}},{{"name":"Message-ID","value":"<id@example.com>"}}],"parts":[{{"mimeType":"text/plain","body":{{"data":"{body_data}"}}}},{{"mimeType":"application/pdf","filename":"a.pdf","body":{{"size":3,"attachmentId":"att_1"}}}}]}}}}"#
        );
        let server = MockServer::start(vec![
            MockResponse::json(200, REFRESH_OK),
            MockResponse::json(200, &response),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let detail = block_on(get(&state, "m1")).unwrap();
        assert_eq!(detail.body_text, "Hallo Welt");
        assert_eq!(detail.attachments.len(), 1);
        assert_eq!(detail.attachments[0].filename, "a.pdf");
        assert_eq!(detail.message_id_header, "<id@example.com>");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn send_rejects_header_injection_and_builds_valid_message() {
        let server = MockServer::start(vec![
            MockResponse::json(200, REFRESH_OK),
            MockResponse::json(200, r#"{"id":"sent1","threadId":"t1"}"#),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let bad = block_on(send(&state, "a@example.com\r\nBcc: x@example.com", None, "Hi", "Text", None, None, None));
        assert!(bad.is_err());

        let sent = block_on(send(
            &state,
            "a@example.com, b@example.de",
            Some("c@example.org"),
            "Grüße",
            "Hallo",
            None,
            None,
            None,
        ))
        .unwrap();
        assert_eq!(sent.id, "sent1");
        let requests = server.requests();
        let request = requests.last().unwrap();
        assert_eq!(request.path, "/gmail/users/me/messages/send");
        assert!(request.body.contains("\"raw\""));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn batch_modify_sends_ids_and_labels() {
        let server = MockServer::start(vec![
            MockResponse::json(200, REFRESH_OK),
            MockResponse::empty(204),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let ids = vec!["m1".to_string(), "m2".to_string()];
        let add = vec!["UNREAD".to_string()];
        let remove = vec!["INBOX".to_string()];
        block_on(batch_modify(&state, &ids, &add, &remove)).unwrap();
        let request = server.requests().pop().unwrap();
        assert_eq!(request.path, "/gmail/users/me/messages/batchModify");
        assert!(request.body.contains("\"m1\""));
        assert!(request.body.contains("\"m2\""));
        assert!(request.body.contains("\"UNREAD\""));
        assert!(request.body.contains("\"INBOX\""));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn batch_rejects_empty_or_invalid_ids_and_labels() {
        let server = MockServer::start(vec![]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        assert!(block_on(batch_modify(&state, &[], &[], &[])).is_err());
        let bad = vec!["../secret".to_string()];
        assert!(block_on(batch_trash(&state, &bad)).is_err());
        let ok = vec!["m1".to_string()];
        let bad_label = vec!["bad label".to_string()];
        assert!(block_on(batch_modify(&state, &ok, &bad_label, &[])).is_err());
        assert!(server.requests().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn batch_trash_and_untrash_call_each_message() {
        let server = MockServer::start(vec![
            MockResponse::json(200, REFRESH_OK),
            MockResponse::empty(204),
            MockResponse::empty(204),
            MockResponse::json(200, REFRESH_OK),
            MockResponse::empty(204),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let ids = vec!["m1".to_string(), "m2".to_string()];
        block_on(batch_trash(&state, &ids)).unwrap();
        block_on(batch_untrash(&state, &ids)).unwrap();
        let paths: Vec<String> = server.requests().into_iter().map(|r| r.path).collect();
        assert!(paths.iter().any(|p| p == "/gmail/users/me/messages/m1/trash"));
        assert!(paths.iter().any(|p| p == "/gmail/users/me/messages/m2/trash"));
        assert!(paths.iter().any(|p| p == "/gmail/users/me/messages/m1/untrash"));
        assert!(paths.iter().any(|p| p == "/gmail/users/me/messages/m2/untrash"));
        std::fs::remove_dir_all(dir).ok();
    }
}
