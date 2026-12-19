//! Drive: Dateilisten, Ordner, Suche, Vorschau und Download.

use crate::error::{AppResult, ErrorDto};
use crate::google::{encode_segment, get_bytes, get_json, get_text, office};
use crate::state::AppState;
use base64::Engine;
use serde::{Deserialize, Serialize};

pub const DRIVE_BASE: &str = "https://www.googleapis.com/drive/v3";
const FILE_LIMIT: usize = 12;
const PAGE_SIZE: usize = 50;
const MAX_PREVIEW_BYTES: u64 = 1_000_000;
const MAX_PREVIEW_CHARS: usize = 200_000;
const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
const MAX_PDF_BYTES: u64 = 15 * 1024 * 1024;
const MAX_OFFICE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_PDF_PAGES: usize = 12;
const MAX_DOWNLOAD_BYTES: usize = 15 * 1024 * 1024;
const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const OFFICE_MIMES: [&str; 3] = [
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub modified: Option<String>,
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveListResult {
    pub files: Vec<DriveFile>,
    pub next_page_token: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrivePreview {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    /// `text`, `image`, `pdf` oder `none`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_base64: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveDownload {
    pub filename: String,
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, Deserialize)]
struct DriveList {
    #[serde(default)]
    files: Vec<RawDriveFile>,
    #[serde(default, rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawDriveFile {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default, rename = "mimeType")]
    mime_type: String,
    #[serde(default, rename = "modifiedTime")]
    modified_time: Option<String>,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    parents: Vec<String>,
}

impl RawDriveFile {
    fn into_file(self) -> DriveFile {
        DriveFile {
            id: self.id,
            name: self.name,
            mime_type: self.mime_type,
            modified: self.modified_time,
            size: self.size,
            parents: self.parents,
        }
    }
}

/// Die letzten zwölf geänderten Dateien für Suche und Dienstprüfung (unverändert).
pub async fn files(state: &AppState) -> AppResult<Vec<DriveFile>> {
    let url = format!(
        "{}/files?pageSize={FILE_LIMIT}&orderBy=modifiedTime%20desc&fields=files(id,name,mimeType,modifiedTime,size)",
        state.drive_base()
    );
    let list: DriveList = get_json(state, &url).await?;

    Ok(list.files.into_iter().map(RawDriveFile::into_file).collect())
}

/// Ordnerinhalt oder Suche mit Seiten.
pub async fn list(
    state: &AppState,
    folder_id: Option<&str>,
    query: Option<&str>,
    page_token: Option<&str>,
) -> AppResult<DriveListResult> {
    let search = query.map(str::trim).filter(|value| !value.is_empty());

    let (q, order_by) = if let Some(search) = search {
        if search.chars().count() > 300 {
            return Err(ErrorDto::new("query_invalid"));
        }
        let escaped = search.replace('\\', "\\\\").replace('\'', "\\'");
        (
            format!("name contains '{escaped}' and trashed = false"),
            "modifiedTime desc".to_string(),
        )
    } else {
        let folder = folder_id.unwrap_or("root").trim();
        if !valid_file_id(folder) {
            return Err(ErrorDto::new("drive_folder_invalid"));
        }
        (
            format!("'{folder}' in parents and trashed = false"),
            "folder,modifiedTime desc".to_string(),
        )
    };

    let page = fetch_list(state, &q, &order_by, PAGE_SIZE, page_token).await?;
    Ok(DriveListResult {
        files: page.files,
        next_page_token: page.next_page_token,
    })
}

/// Alle Google Docs des Kontos für die Docs-Ansicht.
pub async fn documents(state: &AppState) -> AppResult<Vec<DriveFile>> {
    let q = "mimeType = 'application/vnd.google-apps.document' and trashed = false";
    let page = fetch_list(state, q, "modifiedTime desc", 100, None).await?;
    Ok(page.files)
}

async fn fetch_list(
    state: &AppState,
    q: &str,
    order_by: &str,
    page_size: usize,
    page_token: Option<&str>,
) -> AppResult<DriveListResult> {
    let query = {
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        serializer.append_pair("q", q);
        serializer.append_pair("pageSize", &page_size.to_string());
        serializer.append_pair("orderBy", order_by);
        serializer.append_pair(
            "fields",
            "nextPageToken,files(id,name,mimeType,modifiedTime,size,parents)",
        );
        if let Some(token) = page_token.map(str::trim).filter(|value| !value.is_empty()) {
            if token.len() > 1000 || token.chars().any(char::is_control) {
                return Err(ErrorDto::new("query_invalid"));
            }
            serializer.append_pair("pageToken", token);
        }
        serializer.finish()
    };
    let url = format!("{}/files?{query}", state.drive_base());
    let list: DriveList = get_json(state, &url).await?;
    Ok(DriveListResult {
        files: list.files.into_iter().map(RawDriveFile::into_file).collect(),
        next_page_token: list.next_page_token.filter(|token| !token.is_empty()),
    })
}

async fn metadata(state: &AppState, file_id: &str) -> AppResult<RawDriveFile> {
    if !valid_file_id(file_id.trim()) {
        return Err(ErrorDto::new("not_found"));
    }
    let url = format!(
        "{}/files/{}?fields=id,name,mimeType,modifiedTime,size,parents",
        state.drive_base(),
        encode_segment(file_id.trim())
    );
    get_json(state, &url).await
}

/// Liefert eine Vorschau: Text für Google- und Textdateien, Bilddaten für
/// Bilder, gerenderte Seiten für PDFs und Text aus Office-Dateien.
pub async fn preview(state: &AppState, file_id: &str) -> AppResult<DrivePreview> {
    let meta = metadata(state, file_id).await?;
    let base = DrivePreview {
        id: meta.id.clone(),
        name: meta.name.clone(),
        mime_type: meta.mime_type.clone(),
        kind: "none".to_string(),
        text: None,
        data_base64: None,
        pages: Vec::new(),
        page_count: None,
    };

    let export_mime = match meta.mime_type.as_str() {
        "application/vnd.google-apps.document" => Some("text/plain"),
        "application/vnd.google-apps.spreadsheet" => Some("text/csv"),
        "application/vnd.google-apps.presentation" => Some("text/plain"),
        _ => None,
    };

    if let Some(mime) = export_mime {
        let url = format!(
            "{}/files/{}/export?mimeType={}",
            state.drive_base(),
            encode_segment(&meta.id),
            encode_segment(mime)
        );
        let text = get_text(state, &url).await?;
        return Ok(DrivePreview {
            kind: "text".to_string(),
            text: Some(truncate_chars(text)),
            ..base
        });
    }

    if meta.mime_type.starts_with("application/vnd.google-apps.") {
        return Ok(base);
    }

    let media_url = format!(
        "{}/files/{}?alt=media",
        state.drive_base(),
        encode_segment(&meta.id)
    );

    if meta.mime_type.starts_with("image/") {
        if declared_size(&meta) > MAX_IMAGE_BYTES {
            return Ok(base);
        }
        let bytes = get_bytes(state, &media_url).await?;
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Ok(base);
        }
        return Ok(DrivePreview {
            kind: "image".to_string(),
            data_base64: Some(base64::engine::general_purpose::STANDARD.encode(bytes)),
            ..base
        });
    }

    if meta.mime_type == "application/pdf" {
        if declared_size(&meta) > MAX_PDF_BYTES {
            return Ok(base);
        }
        let bytes = get_bytes(state, &media_url).await?;
        if bytes.len() as u64 > MAX_PDF_BYTES {
            return Ok(base);
        }
        let pages = render_pdf_pages(&bytes);
        let page_count = pages.len() as u32;
        return Ok(DrivePreview {
            kind: "pdf".to_string(),
            pages,
            page_count: Some(page_count),
            ..base
        });
    }

    if OFFICE_MIMES.contains(&meta.mime_type.as_str()) {
        if declared_size(&meta) > MAX_OFFICE_BYTES {
            return Ok(base);
        }
        let bytes = get_bytes(state, &media_url).await?;
        if bytes.len() as u64 > MAX_OFFICE_BYTES {
            return Ok(base);
        }
        if let Some(text) = office::extract(&meta.mime_type, &bytes) {
            return Ok(DrivePreview {
                kind: "text".to_string(),
                text: Some(truncate_chars(text)),
                ..base
            });
        }
        return Ok(base);
    }

    let is_text = meta.mime_type.starts_with("text/")
        || matches!(
            meta.mime_type.as_str(),
            "application/json" | "application/xml" | "application/javascript" | "application/x-yaml"
        );
    if !is_text {
        return Ok(base);
    }

    if declared_size(&meta) > MAX_PREVIEW_BYTES {
        return Ok(base);
    }

    let bytes = get_bytes(state, &media_url).await?;
    if bytes.len() as u64 > MAX_PREVIEW_BYTES {
        return Ok(base);
    }
    let text = String::from_utf8_lossy(&bytes).to_string();
    Ok(DrivePreview {
        kind: "text".to_string(),
        text: Some(truncate_chars(text)),
        ..base
    })
}

fn declared_size(meta: &RawDriveFile) -> u64 {
    meta.size
        .as_deref()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0)
}

#[cfg(target_os = "android")]
fn render_pdf_pages(bytes: &[u8]) -> Vec<String> {
    use jni::objects::{JObject, JObjectArray, JString, JValue};
    use jni::JavaVM;

    let attempt = (|| -> jni::errors::Result<Vec<String>> {
        let context = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(context.context().cast()) };

        let outcome = env.with_local_frame(32, |env| {
            let input = env.byte_array_from_slice(bytes)?;
            let value = env.call_method(
                &activity,
                "renderPdfPages",
                "([BI)[Ljava/lang/String;",
                &[
                    JValue::from(&input),
                    JValue::Int(MAX_PDF_PAGES as i32),
                ],
            )?;
            let array = JObjectArray::from(value.l()?);
            let length = env.get_array_length(&array)?;
            let mut pages = Vec::with_capacity(length as usize);
            for index in 0..length {
                let item = env.get_object_array_element(&array, index)?;
                let text: String = env.get_string(&JString::from(item))?.into();
                if !text.is_empty() {
                    pages.push(text);
                }
            }
            Ok(pages)
        });

        match outcome {
            Ok(pages) => Ok(pages),
            Err(error) => {
                let _ = env.exception_clear();
                Err(error)
            }
        }
    })();

    attempt.unwrap_or_default()
}

#[cfg(not(target_os = "android"))]
fn render_pdf_pages(_bytes: &[u8]) -> Vec<String> {
    Vec::new()
}

/// Lädt eine Datei herunter. Google-Dateien werden als PDF exportiert.
pub async fn download(state: &AppState, file_id: &str) -> AppResult<DriveDownload> {
    let meta = metadata(state, file_id).await?;
    if meta.mime_type == FOLDER_MIME {
        return Err(ErrorDto::new("file_is_folder"));
    }

    let (url, filename, mime_type) = if meta.mime_type.starts_with("application/vnd.google-apps.") {
        let filename = if meta.name.to_lowercase().ends_with(".pdf") {
            meta.name.clone()
        } else {
            format!("{}.pdf", meta.name)
        };
        (
            format!(
                "{}/files/{}/export?mimeType={}",
                state.drive_base(),
                encode_segment(&meta.id),
                encode_segment("application/pdf")
            ),
            filename,
            "application/pdf".to_string(),
        )
    } else {
        (
            format!(
                "{}/files/{}?alt=media",
                state.drive_base(),
                encode_segment(&meta.id)
            ),
            if meta.name.is_empty() {
                "download".to_string()
            } else {
                meta.name.clone()
            },
            if meta.mime_type.is_empty() {
                "application/octet-stream".to_string()
            } else {
                meta.mime_type.clone()
            },
        )
    };

    if !meta.mime_type.starts_with("application/vnd.google-apps.") {
        if let Some(size) = meta
            .size
            .as_deref()
            .and_then(|value| value.parse::<u64>().ok())
        {
            if size > MAX_DOWNLOAD_BYTES as u64 {
                return Err(ErrorDto::new("file_too_large"));
            }
        }
    }

    let bytes = get_bytes(state, &url).await?;
    if bytes.len() > MAX_DOWNLOAD_BYTES {
        return Err(ErrorDto::new("file_too_large"));
    }
    Ok(DriveDownload {
        filename,
        mime_type,
        data_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

fn truncate_chars(text: String) -> String {
    text.chars().take(MAX_PREVIEW_CHARS).collect()
}

fn valid_file_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 300
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '!'))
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

    fn test_state(server: &MockServer, store: Arc<MemoryStore>) -> (AppState, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "gotama-drive-{}-{}",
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
    fn files_use_fixed_endpoint_and_keep_metadata_as_plain_data() {
        let server = MockServer::start(vec![
            MockResponse::json(
                200,
                r#"{"access_token":"access-1","expires_in":3599,"token_type":"Bearer"}"#,
            ),
            MockResponse::json(
                200,
                r#"{"files":[{"id":"../../etc/passwd","name":"<script>alert(1)</script>; $(touch /tmp/pwned)","mimeType":"text/plain","modifiedTime":"2026-12-16T10:00:00.000Z","size":"12"}]}"#,
            ),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let files = block_on(files(&state)).unwrap();

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].id, "../../etc/passwd");
        assert_eq!(files[0].name, "<script>alert(1)</script>; $(touch /tmp/pwned)");
        assert_eq!(files[0].mime_type, "text/plain");

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[1].path,
            "/drive/files?pageSize=12&orderBy=modifiedTime%20desc&fields=files(id,name,mimeType,modifiedTime,size)"
        );

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn list_searches_and_lists_folders() {
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, r#"{"files":[{"id":"f1","name":"Ordner","mimeType":"application/vnd.google-apps.folder"}],"nextPageToken":"n1"}"#),
            MockResponse::json(200, r#"{"files":[]}"#),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let result = block_on(list(&state, None, None, None)).unwrap();
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.next_page_token.as_deref(), Some("n1"));
        assert!(server.requests()[1].path.contains("q=%27root%27+in+parents"));

        let result = block_on(list(&state, None, Some("a'b"), None)).unwrap();
        assert!(result.files.is_empty());
        let path = &server.requests()[2].path;
        assert!(path.contains("name+contains+%27a%5C%27b%27+and+trashed+%3D+false"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn preview_and_download_export_google_docs() {
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, r#"{"id":"doc1","name":"Brief","mimeType":"application/vnd.google-apps.document"}"#),
            MockResponse { status: 200, body: "Hallo Welt".to_string(), content_type: "text/plain".to_string() },
            MockResponse::json(200, r#"{"id":"doc1","name":"Brief","mimeType":"application/vnd.google-apps.document"}"#),
            MockResponse { status: 200, body: "%PDF".to_string(), content_type: "application/pdf".to_string() },
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let preview = block_on(preview(&state, "doc1")).unwrap();
        assert_eq!(preview.kind, "text");
        assert_eq!(preview.text.as_deref(), Some("Hallo Welt"));

        let download = block_on(download(&state, "doc1")).unwrap();
        assert_eq!(download.filename, "Brief.pdf");
        assert_eq!(download.mime_type, "application/pdf");
        assert_eq!(
            base64::engine::general_purpose::STANDARD.decode(download.data_base64).unwrap(),
            b"%PDF"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn preview_returns_image_data() {
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, r#"{"id":"img1","name":"Foto.png","mimeType":"image/png","size":"4"}"#),
            MockResponse { status: 200, body: "PNG!".to_string(), content_type: "image/png".to_string() },
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let preview = block_on(preview(&state, "img1")).unwrap();
        assert_eq!(preview.kind, "image");
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(preview.data_base64.unwrap())
                .unwrap(),
            b"PNG!"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn preview_returns_pdf_result_with_page_field() {
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, r#"{"id":"pdf1","name":"Bericht.pdf","mimeType":"application/pdf","size":"4"}"#),
            MockResponse { status: 200, body: "%PDF".to_string(), content_type: "application/pdf".to_string() },
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let preview = block_on(preview(&state, "pdf1")).unwrap();
        assert_eq!(preview.kind, "pdf");
        assert_eq!(preview.page_count, Some(preview.pages.len() as u32));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn preview_rejects_invalid_file_ids() {
        let server = MockServer::start(vec![]);
        let store = Arc::new(MemoryStore::available());
        let (state, dir) = test_state(&server, store);
        let error = block_on(preview(&state, "../../etc/passwd")).unwrap_err();
        assert!(error.is("not_found"));
        std::fs::remove_dir_all(dir).ok();
    }
}
