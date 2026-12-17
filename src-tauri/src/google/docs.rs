//! Google Docs: Dokumente auflisten, lesen, erstellen und Text bearbeiten.

use crate::error::{AppResult, ErrorDto};
use crate::google::drive::{self, DriveFile};
use crate::google::{encode_segment, get_json, send_json};
use crate::state::AppState;
use serde::Serialize;
use serde_json::{json, Value};

const MAX_DOC_CHARS: usize = 500_000;
const MAX_TITLE_CHARS: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsDocument {
    pub document_id: String,
    pub title: String,
    pub revision_id: String,
    pub text: String,
    pub editable: bool,
    #[serde(default)]
    pub blocks: Vec<DocsBlock>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsBlock {
    /// `title`, `subtitle`, `heading`, `paragraph`, `listItem` oder `table`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<DocsRun>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ordered: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsRun {
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

struct RawDocument {
    document: DocsDocument,
    end_index: i64,
}

pub async fn list(state: &AppState) -> AppResult<Vec<DriveFile>> {
    drive::documents(state).await
}

pub async fn get(state: &AppState, document_id: &str) -> AppResult<DocsDocument> {
    Ok(fetch(state, document_id).await?.document)
}

/// Legt ein neues, leeres Dokument im Stammordner von Google Drive an.
pub async fn create(state: &AppState, title: &str) -> AppResult<DocsDocument> {
    let title = title.trim();
    if title.is_empty() {
        return Err(ErrorDto::new("doc_title_required"));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(ErrorDto::new("doc_title_too_long"));
    }

    let url = format!("{}/documents", state.docs_base());
    let created: Value = send_json(
        state,
        reqwest::Method::POST,
        &url,
        json!({ "title": title }),
    )
    .await?;
    let id = created
        .get("documentId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| ErrorDto::new("invalid_response"))?
        .to_string();
    get(state, &id).await
}

/// Ersetzt den Text eines einfachen Dokuments (nur Absätze, keine Tabellen
/// oder eingebetteten Objekte). Formatierung kann dabei verloren gehen; die
/// Oberfläche weist darauf hin und zeigt den aktuellen Text vorher an.
pub async fn update(state: &AppState, document_id: &str, text: &str) -> AppResult<DocsDocument> {
    let raw = fetch(state, document_id).await?;
    if !raw.document.editable {
        return Err(ErrorDto::new("doc_complex"));
    }
    let normalized = text.replace("\r\n", "\n");
    if normalized.chars().count() > MAX_DOC_CHARS {
        return Err(ErrorDto::new("doc_too_long"));
    }

    let mut requests = Vec::new();
    if raw.end_index > 2 {
        requests.push(json!({
            "deleteContentRange": {
                "range": { "startIndex": 1, "endIndex": raw.end_index - 1 }
            }
        }));
    }
    if !normalized.is_empty() {
        requests.push(json!({
            "insertText": {
                "location": { "index": 1 },
                "text": normalized
            }
        }));
    }
    if requests.is_empty() {
        return Ok(raw.document);
    }

    let url = format!(
        "{}/documents/{}:batchUpdate",
        state.docs_base(),
        encode_segment(document_id.trim())
    );
    crate::google::send_no_content(
        state,
        reqwest::Method::POST,
        &url,
        Some(json!({ "requests": requests })),
    )
    .await?;
    get(state, document_id).await
}

async fn fetch(state: &AppState, document_id: &str) -> AppResult<RawDocument> {
    let id = document_id.trim();
    if id.is_empty() || id.len() > 300 || id.chars().any(char::is_control) {
        return Err(ErrorDto::new("not_found"));
    }
    let url = format!("{}/documents/{}", state.docs_base(), encode_segment(id));
    let value: Value = get_json(state, &url).await?;

    let document_id = value
        .get("documentId")
        .and_then(Value::as_str)
        .unwrap_or(id)
        .to_string();
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let revision_id = value
        .get("revisionId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let mut editable = value
        .get("inlineObjects")
        .and_then(Value::as_object)
        .map(|objects| objects.is_empty())
        .unwrap_or(true);
    let lists = value.get("lists");
    let mut text = String::new();
    let mut blocks = Vec::new();
    let mut end_index = 2i64;

    if let Some(content) = value
        .get("body")
        .and_then(|body| body.get("content"))
        .and_then(Value::as_array)
    {
        for element in content {
            if let Some(index) = element.get("endIndex").and_then(Value::as_i64) {
                end_index = end_index.max(index);
            }
            extract_element(element, &mut text, &mut blocks, &mut editable, lists);
        }
    }

    Ok(RawDocument {
        document: DocsDocument {
            document_id,
            title,
            revision_id,
            text,
            editable,
            blocks,
        },
        end_index,
    })
}

fn extract_element(
    element: &Value,
    out: &mut String,
    blocks: &mut Vec<DocsBlock>,
    editable: &mut bool,
    lists: Option<&Value>,
) {
    if let Some(paragraph) = element.get("paragraph") {
        extract_paragraph(paragraph, lists, out, blocks, editable);
    }

    if let Some(table) = element.get("table") {
        *editable = false;
        let mut rows = Vec::new();
        if let Some(table_rows) = table.get("rows").and_then(Value::as_array) {
            for row in table_rows {
                let mut cells_out = Vec::new();
                if let Some(cells) = row.get("tableCells").and_then(Value::as_array) {
                    for cell in cells {
                        let mut cell_text = String::new();
                        if let Some(content) = cell.get("content").and_then(Value::as_array) {
                            for child in content {
                                extract_cell_text(child, out, &mut cell_text, editable);
                            }
                        }
                        cells_out.push(cell_text.trim().to_string());
                    }
                }
                rows.push(cells_out);
            }
        }
        blocks.push(DocsBlock {
            kind: "table".to_string(),
            level: None,
            runs: Vec::new(),
            text: String::new(),
            ordered: false,
            rows,
        });
    }

    if let Some(toc) = element.get("tableOfContents") {
        if let Some(content) = toc.get("content").and_then(Value::as_array) {
            for child in content {
                extract_element(child, out, blocks, editable, lists);
            }
        }
    }
}

fn extract_paragraph(
    paragraph: &Value,
    lists: Option<&Value>,
    out: &mut String,
    blocks: &mut Vec<DocsBlock>,
    editable: &mut bool,
) {
    let mut runs: Vec<DocsRun> = Vec::new();
    if let Some(elements) = paragraph.get("elements").and_then(Value::as_array) {
        for part in elements {
            if part.get("inlineObjectElement").is_some() {
                *editable = false;
            }
            let Some(content) = part
                .get("textRun")
                .and_then(|run| run.get("content"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let content = content
                .strip_suffix("\r\n")
                .or_else(|| content.strip_suffix('\n'))
                .unwrap_or(content);
            if content.is_empty() {
                continue;
            }
            let style = part.get("textRun").and_then(|run| run.get("textStyle"));
            let flag = |name: &str| {
                style
                    .and_then(|value| value.get(name))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            };
            let run = DocsRun {
                text: content.to_string(),
                bold: flag("bold"),
                italic: flag("italic"),
                underline: flag("underline"),
                strike: flag("strikethrough"),
            };
            if let Some(last) = runs.last_mut() {
                if last.bold == run.bold
                    && last.italic == run.italic
                    && last.underline == run.underline
                    && last.strike == run.strike
                {
                    last.text.push_str(&run.text);
                    continue;
                }
            }
            runs.push(run);
        }
    }

    let plain: String = runs.iter().map(|run| run.text.as_str()).collect();
    out.push_str(&plain);
    out.push('\n');

    if plain.trim().is_empty() {
        return;
    }

    let style = paragraph
        .get("paragraphStyle")
        .and_then(|value| value.get("namedStyleType"))
        .and_then(Value::as_str)
        .unwrap_or("NORMAL_TEXT");

    let (kind, level, ordered) = if let Some(bullet) = paragraph.get("bullet") {
        let nesting = bullet
            .get("nestingLevel")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u8;
        let list_id = bullet.get("listId").and_then(Value::as_str).unwrap_or("");
        (
            "listItem",
            Some(nesting.min(8)),
            list_ordered(lists, list_id, nesting),
        )
    } else {
        match style {
            "TITLE" => ("title", None, false),
            "SUBTITLE" => ("subtitle", None, false),
            value if value.starts_with("HEADING_") => {
                let level = value
                    .trim_start_matches("HEADING_")
                    .parse::<u8>()
                    .unwrap_or(1)
                    .clamp(1, 6);
                ("heading", Some(level), false)
            }
            _ => ("paragraph", None, false),
        }
    };

    blocks.push(DocsBlock {
        kind: kind.to_string(),
        level,
        runs,
        text: plain,
        ordered,
        rows: Vec::new(),
    });
}

fn list_ordered(lists: Option<&Value>, list_id: &str, level: u8) -> bool {
    let Some(lists) = lists.and_then(Value::as_object) else {
        return false;
    };
    let Some(levels) = lists
        .get(list_id)
        .and_then(|entry| entry.get("listProperties"))
        .and_then(|props| props.get("nestingLevels"))
        .and_then(Value::as_array)
    else {
        return false;
    };
    let Some(glyph) = levels
        .get(level as usize)
        .and_then(|entry| entry.get("glyphType"))
        .and_then(Value::as_str)
    else {
        return false;
    };
    !matches!(glyph, "BULLET" | "GLYPH_TYPE_UNSPECIFIED" | "")
}

fn extract_cell_text(
    element: &Value,
    out: &mut String,
    cell_out: &mut String,
    editable: &mut bool,
) {
    if let Some(paragraph) = element.get("paragraph") {
        if let Some(elements) = paragraph.get("elements").and_then(Value::as_array) {
            for part in elements {
                if part.get("inlineObjectElement").is_some() {
                    *editable = false;
                }
                if let Some(content) = part
                    .get("textRun")
                    .and_then(|run| run.get("content"))
                    .and_then(Value::as_str)
                {
                    out.push_str(content);
                    cell_out.push_str(content);
                }
            }
        }
    }

    if let Some(nested) = element.get("table") {
        if let Some(rows) = nested.get("rows").and_then(Value::as_array) {
            for row in rows {
                if let Some(cells) = row.get("tableCells").and_then(Value::as_array) {
                    for cell in cells {
                        if let Some(content) = cell.get("content").and_then(Value::as_array) {
                            for child in content {
                                extract_cell_text(child, out, cell_out, editable);
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(toc) = element.get("tableOfContents") {
        if let Some(content) = toc.get("content").and_then(Value::as_array) {
            for child in content {
                extract_cell_text(child, out, cell_out, editable);
            }
        }
    }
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

    const DOC: &str = r#"{"documentId":"doc1","title":"Brief","revisionId":"r1","body":{"content":[{"startIndex":1,"endIndex":13,"paragraph":{"elements":[{"startIndex":1,"endIndex":13,"textRun":{"content":"Hallo Welt\r\n"}}]}}]},"inlineObjects":{}}"#;

    fn test_state(server: &MockServer, store: Arc<MemoryStore>) -> (AppState, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "gotama-docs-{}-{}",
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
    fn get_reads_text_and_marks_complex_documents() {
        let complex = r#"{"documentId":"doc2","title":"Tabelle","body":{"content":[{"endIndex":2},{"endIndex":20,"table":{"rows":[{"tableCells":[{"content":[{"paragraph":{"elements":[{"textRun":{"content":"Zelle"}}]}}]}]}]}}]}}"#;
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, DOC),
            MockResponse::json(200, complex),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let doc = block_on(get(&state, "doc1")).unwrap();
        assert_eq!(doc.title, "Brief");
        assert_eq!(doc.text.trim(), "Hallo Welt");
        assert!(doc.editable);
        assert_eq!(doc.blocks.len(), 1);
        assert_eq!(doc.blocks[0].kind, "paragraph");
        assert_eq!(doc.blocks[0].text, "Hallo Welt");

        let table = block_on(get(&state, "doc2")).unwrap();
        assert!(!table.editable);
        assert!(table.text.contains("Zelle"));
        assert_eq!(table.blocks.len(), 1);
        assert_eq!(table.blocks[0].kind, "table");
        assert_eq!(table.blocks[0].rows, vec![vec!["Zelle".to_string()]]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn get_extracts_headings_formatting_and_lists() {
        let rich = r#"{
            "documentId":"doc3","title":"Bericht","revisionId":"r1",
            "lists":{"list-1":{"listProperties":{"nestingLevels":[{"glyphType":"DECIMAL"}]}}},
            "inlineObjects":{},
            "body":{"content":[
                {"endIndex":2},
                {"paragraph":{"paragraphStyle":{"namedStyleType":"HEADING_1"},"elements":[{"textRun":{"content":"Titel\r\n"}}]}},
                {"paragraph":{"elements":[{"textRun":{"content":"Fett ","textStyle":{"bold":true}}},{"textRun":{"content":"und kursiv\r\n","textStyle":{"italic":true}}}]}},
                {"paragraph":{"bullet":{"listId":"list-1","nestingLevel":0},"elements":[{"textRun":{"content":"Erster Punkt\r\n"}}]}},
                {"paragraph":{"bullet":{"listId":"list-2","nestingLevel":1},"elements":[{"textRun":{"content":"Unterpunkt\r\n"}}]}}
            ]}
        }"#;
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, rich),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let doc = block_on(get(&state, "doc3")).unwrap();
        assert!(doc.editable);
        assert_eq!(doc.blocks.len(), 4);
        assert_eq!(doc.blocks[0].kind, "heading");
        assert_eq!(doc.blocks[0].level, Some(1));
        assert_eq!(doc.blocks[1].kind, "paragraph");
        assert!(doc.blocks[1].runs[0].bold);
        assert!(doc.blocks[1].runs[1].italic);
        assert_eq!(doc.blocks[2].kind, "listItem");
        assert!(doc.blocks[2].ordered);
        assert_eq!(doc.blocks[3].kind, "listItem");
        assert_eq!(doc.blocks[3].level, Some(1));
        assert!(!doc.blocks[3].ordered);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn update_sends_delete_and_insert_requests() {
        let updated = r#"{"documentId":"doc1","title":"Brief","revisionId":"r2","body":{"content":[{"endIndex":8,"paragraph":{"elements":[{"textRun":{"content":"Neu\r\n"}}]}}]},"inlineObjects":{}}"#;
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, DOC),
            MockResponse::json(200, r#"{"replies":[{}]}"#),
            MockResponse::json(200, updated),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let doc = block_on(update(&state, "doc1", "Neu")).unwrap();
        assert_eq!(doc.revision_id, "r2");
        let request = server.requests()[2].clone();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/docs/documents/doc1:batchUpdate");
        assert!(request.body.contains("deleteContentRange"));
        assert!(request.body.contains("\"endIndex\":12"));
        assert!(request.body.contains("\"text\":\"Neu\""));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn create_posts_title_and_returns_document() {
        let created = r#"{"documentId":"doc9","title":"Neue Notiz","revisionId":"r1","body":{"content":[{"endIndex":2}]},"inlineObjects":{}}"#;
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, r#"{"documentId":"doc9"}"#),
            MockResponse::json(200, created),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let doc = block_on(create(&state, "  Neue Notiz  ")).unwrap();
        assert_eq!(doc.document_id, "doc9");
        assert_eq!(doc.title, "Neue Notiz");
        assert!(doc.blocks.is_empty());
        let request = server.requests()[1].clone();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/docs/documents");
        assert!(request.body.contains("\"title\":\"Neue Notiz\""));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn create_rejects_empty_and_long_titles() {
        let server = MockServer::start(vec![]);
        let store = Arc::new(MemoryStore::available());
        let (state, dir) = test_state(&server, store);

        let empty = block_on(create(&state, "   ")).unwrap_err();
        assert_eq!(empty.code, "doc_title_required");
        let long = block_on(create(&state, &"x".repeat(201))).unwrap_err();
        assert_eq!(long.code, "doc_title_too_long");
        std::fs::remove_dir_all(dir).ok();
    }
}
