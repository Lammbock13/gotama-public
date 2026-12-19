//! Google Docs: Dokumente auflisten, lesen, erstellen und Text bearbeiten.

use crate::error::{AppResult, ErrorDto};
use crate::google::drive::{self, DriveFile};
use crate::google::{encode_segment, get_json, send_json};
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const MAX_DOC_CHARS: usize = 500_000;
const MAX_TITLE_CHARS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsBlock {
    /// `title`, `subtitle`, `heading`, `paragraph`, `listItem`, `image` oder `table`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<DocsRun>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ordered: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<String>>,
    /// Bild-Adresse für Blöcke der Art `image`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uri: String,
    /// Absatzausrichtung: `LEFT`, `CENTER` oder `RIGHT`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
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

fn valid_uri(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 2000
        && !value.chars().any(char::is_control)
        && (value.starts_with("https://") || value.starts_with("http://"))
}

fn valid_link(value: &str) -> bool {
    valid_uri(value) || (value.len() <= 2000 && value.starts_with("mailto:"))
}

fn clean_text(input: &str) -> String {
    input
        .chars()
        .map(|ch| {
            if ch == '\r' || ch == '\n' || ch == '\t' {
                ' '
            } else if ch.is_control() {
                '\u{FFFD}'
            } else {
                ch
            }
        })
        .collect()
}

fn utf16_len(value: &str) -> i64 {
    value.encode_utf16().count() as i64
}

/// Ersetzt den Inhalt eines Dokuments durch die übergebenen Blöcke und erhält
/// dabei Formatierung, Listen, Ausrichtung, Links und eingebundene Bilder.
/// Tabellen und Objekte ohne feste Bild-Adresse bleiben schreibgeschützt.
pub async fn update(
    state: &AppState,
    document_id: &str,
    blocks: &[DocsBlock],
) -> AppResult<DocsDocument> {
    let raw = fetch(state, document_id).await?;
    if !raw.document.editable {
        return Err(ErrorDto::new("doc_complex"));
    }
    if blocks.len() > 20_000 {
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

    struct TextStyleSpan {
        start: i64,
        end: i64,
        run: DocsRun,
    }
    struct ParagraphRange {
        start: i64,
        end: i64,
        kind: String,
        level: u8,
        alignment: Option<String>,
    }
    struct ListRange {
        start: i64,
        end: i64,
        ordered: bool,
    }
    struct ImagePlacement {
        index: i64,
        uri: String,
    }

    let mut full_text = String::new();
    let mut cursor = 1i64;
    let mut total_chars = 0usize;
    let mut text_spans: Vec<TextStyleSpan> = Vec::new();
    let mut paragraphs: Vec<ParagraphRange> = Vec::new();
    let mut list_ranges: Vec<ListRange> = Vec::new();
    let mut images: Vec<ImagePlacement> = Vec::new();

    for block in blocks {
        let kind = block.kind.as_str();
        let alignment = match block.alignment.as_deref() {
            Some("LEFT") => Some("LEFT".to_string()),
            Some("CENTER") => Some("CENTER".to_string()),
            Some("RIGHT") => Some("RIGHT".to_string()),
            Some("JUSTIFIED") => Some("JUSTIFIED".to_string()),
            Some("") | None => None,
            _ => return Err(ErrorDto::new("doc_invalid")),
        };

        if kind == "image" {
            if !valid_uri(&block.uri) {
                return Err(ErrorDto::new("doc_invalid"));
            }
            let start = cursor;
            full_text.push('\n');
            cursor += 1;
            images.push(ImagePlacement {
                index: start,
                uri: block.uri.clone(),
            });
            paragraphs.push(ParagraphRange {
                start,
                end: cursor,
                kind: "paragraph".to_string(),
                level: 1,
                alignment,
            });
            continue;
        }

        let valid_kind = matches!(
            kind,
            "title" | "subtitle" | "heading" | "paragraph" | "listItem"
        );
        if !valid_kind {
            return Err(ErrorDto::new("doc_invalid"));
        }
        let level = block.level.unwrap_or(1).clamp(1, 6);

        let mut runs: Vec<DocsRun> = Vec::new();
        let source_runs: Vec<DocsRun> = if block.runs.is_empty() {
            if block.text.is_empty() {
                Vec::new()
            } else {
                vec![DocsRun {
                    text: block.text.clone(),
                    bold: false,
                    italic: false,
                    underline: false,
                    strike: false,
                    link: String::new(),
                }]
            }
        } else {
            block.runs.clone()
        };
        for run in &source_runs {
            let text = clean_text(&run.text);
            if text.is_empty() {
                continue;
            }
            let link = if run.link.is_empty() {
                String::new()
            } else {
                if !valid_link(&run.link) {
                    return Err(ErrorDto::new("doc_invalid"));
                }
                run.link.clone()
            };
            total_chars += text.chars().count();
            if total_chars > MAX_DOC_CHARS {
                return Err(ErrorDto::new("doc_too_long"));
            }
            let cleaned = DocsRun {
                text,
                bold: run.bold,
                italic: run.italic,
                underline: run.underline,
                strike: run.strike,
                link,
            };
            if let Some(last) = runs.last_mut() {
                if last.bold == cleaned.bold
                    && last.italic == cleaned.italic
                    && last.underline == cleaned.underline
                    && last.strike == cleaned.strike
                    && last.link == cleaned.link
                {
                    last.text.push_str(&cleaned.text);
                    continue;
                }
            }
            runs.push(cleaned);
        }

        let start = cursor;
        for run in &runs {
            let length = utf16_len(&run.text);
            if run.bold || run.italic || run.underline || run.strike || !run.link.is_empty() {
                text_spans.push(TextStyleSpan {
                    start: cursor,
                    end: cursor + length,
                    run: run.clone(),
                });
            }
            full_text.push_str(&run.text);
            cursor += length;
        }
        full_text.push('\n');
        cursor += 1;

        if kind == "listItem" {
            if let Some(last) = list_ranges.last_mut() {
                if last.end == start && last.ordered == block.ordered {
                    last.end = cursor;
                } else {
                    list_ranges.push(ListRange {
                        start,
                        end: cursor,
                        ordered: block.ordered,
                    });
                }
            } else {
                list_ranges.push(ListRange {
                    start,
                    end: cursor,
                    ordered: block.ordered,
                });
            }
        }

        paragraphs.push(ParagraphRange {
            start,
            end: cursor,
            kind: kind.to_string(),
            level,
            alignment,
        });
    }

    if !full_text.is_empty() {
        requests.push(json!({
            "insertText": {
                "location": { "index": 1 },
                "text": full_text
            }
        }));
    }

    for list in &list_ranges {
        requests.push(json!({
            "createParagraphBullets": {
                "range": { "startIndex": list.start, "endIndex": list.end },
                "bulletPreset": if list.ordered {
                    "NUMBERED_DECIMAL_ALPHA_ROMAN"
                } else {
                    "BULLET_DISC_CIRCLE_SQUARE"
                }
            }
        }));
    }

    for paragraph in &paragraphs {
        let named_style = match paragraph.kind.as_str() {
            "title" => Some("TITLE".to_string()),
            "subtitle" => Some("SUBTITLE".to_string()),
            "heading" => Some(format!("HEADING_{}", paragraph.level)),
            "paragraph" => Some("NORMAL_TEXT".to_string()),
            _ => None,
        };
        if named_style.is_none() && paragraph.alignment.is_none() {
            continue;
        }
        let mut style = serde_json::Map::new();
        let mut fields: Vec<&str> = Vec::new();
        if let Some(value) = &named_style {
            style.insert("namedStyleType".to_string(), json!(value));
            fields.push("namedStyleType");
        }
        if let Some(value) = &paragraph.alignment {
            style.insert("alignment".to_string(), json!(value));
            fields.push("alignment");
        }
        requests.push(json!({
            "updateParagraphStyle": {
                "range": { "startIndex": paragraph.start, "endIndex": paragraph.end },
                "paragraphStyle": Value::Object(style),
                "fields": fields.join(",")
            }
        }));
    }

    for span in &text_spans {
        if span.end <= span.start {
            continue;
        }
        let mut style = serde_json::Map::new();
        let mut fields: Vec<&str> = Vec::new();
        if span.run.bold {
            style.insert("bold".to_string(), json!(true));
            fields.push("bold");
        }
        if span.run.italic {
            style.insert("italic".to_string(), json!(true));
            fields.push("italic");
        }
        if span.run.underline {
            style.insert("underline".to_string(), json!(true));
            fields.push("underline");
        }
        if span.run.strike {
            style.insert("strikethrough".to_string(), json!(true));
            fields.push("strikethrough");
        }
        if !span.run.link.is_empty() {
            style.insert("link".to_string(), json!({ "url": span.run.link }));
            fields.push("link");
        }
        if fields.is_empty() {
            continue;
        }
        requests.push(json!({
            "updateTextStyle": {
                "range": { "startIndex": span.start, "endIndex": span.end },
                "textStyle": Value::Object(style),
                "fields": fields.join(",")
            }
        }));
    }

    // Bilder von hinten einfügen, damit die berechneten Indizes davor gültig bleiben.
    for image in images.iter().rev() {
        requests.push(json!({
            "insertInlineImage": {
                "location": { "index": image.index },
                "uri": image.uri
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

    let inline_objects = value.get("inlineObjects");
    let mut editable = true;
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
            extract_element(
                element,
                inline_objects,
                &mut text,
                &mut blocks,
                &mut editable,
                lists,
            );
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

/// Liest die Bild-Adresse eines eingebetteten Objekts. `sourceUri` ist eine
/// feste, öffentlich erreichbare Adresse und damit wieder einfügbar. Fehlt sie,
/// bleibt das Objekt sichtbar, aber das Dokument schreibgeschützt.
fn image_from_part(part: &Value, inline_objects: Option<&Value>) -> Option<(String, bool)> {
    let id = part
        .get("inlineObjectElement")?
        .get("inlineObjectId")
        .and_then(Value::as_str)?;
    let props = inline_objects?
        .get(id)?
        .get("inlineObjectProperties")?
        .get("embeddedObject")?
        .get("imageProperties")?;
    if let Some(source) = props
        .get("sourceUri")
        .and_then(Value::as_str)
        .filter(|value| valid_uri(value))
    {
        return Some((source.to_string(), true));
    }
    props
        .get("contentUri")
        .and_then(Value::as_str)
        .filter(|value| valid_uri(value))
        .map(|value| (value.to_string(), false))
}

fn extract_element(
    element: &Value,
    inline_objects: Option<&Value>,
    out: &mut String,
    blocks: &mut Vec<DocsBlock>,
    editable: &mut bool,
    lists: Option<&Value>,
) {
    if let Some(paragraph) = element.get("paragraph") {
        extract_paragraph(paragraph, inline_objects, lists, out, blocks, editable);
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
                                extract_cell_text(
                                    child,
                                    inline_objects,
                                    out,
                                    &mut cell_text,
                                    editable,
                                );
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
            uri: String::new(),
            alignment: None,
        });
    }

    if let Some(toc) = element.get("tableOfContents") {
        if let Some(content) = toc.get("content").and_then(Value::as_array) {
            for child in content {
                extract_element(child, inline_objects, out, blocks, editable, lists);
            }
        }
    }
}

fn extract_paragraph(
    paragraph: &Value,
    inline_objects: Option<&Value>,
    lists: Option<&Value>,
    out: &mut String,
    blocks: &mut Vec<DocsBlock>,
    editable: &mut bool,
) {
    let mut runs: Vec<DocsRun> = Vec::new();
    let mut images: Vec<String> = Vec::new();
    if let Some(elements) = paragraph.get("elements").and_then(Value::as_array) {
        for part in elements {
            if part.get("inlineObjectElement").is_some() {
                match image_from_part(part, inline_objects) {
                    Some((uri, safe)) => {
                        if !safe {
                            *editable = false;
                        }
                        images.push(uri);
                    }
                    None => *editable = false,
                }
                continue;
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
            let link = style
                .and_then(|value| value.get("link"))
                .and_then(|link| link.get("url"))
                .and_then(Value::as_str)
                .filter(|value| valid_link(value))
                .unwrap_or("")
                .to_string();
            let run = DocsRun {
                text: content.to_string(),
                bold: flag("bold"),
                italic: flag("italic"),
                underline: flag("underline"),
                strike: flag("strikethrough"),
                link,
            };
            if let Some(last) = runs.last_mut() {
                if last.bold == run.bold
                    && last.italic == run.italic
                    && last.underline == run.underline
                    && last.strike == run.strike
                    && last.link == run.link
                {
                    last.text.push_str(&run.text);
                    continue;
                }
            }
            runs.push(run);
        }
    }

    let plain: String = runs.iter().map(|run| run.text.as_str()).collect();
    if !plain.is_empty() {
        out.push_str(&plain);
        out.push('\n');
    }

    if !plain.trim().is_empty() {
        let paragraph_style = paragraph.get("paragraphStyle");
        let style = paragraph_style
            .and_then(|value| value.get("namedStyleType"))
            .and_then(Value::as_str)
            .unwrap_or("NORMAL_TEXT");
        let alignment = paragraph_style
            .and_then(|value| value.get("alignment"))
            .and_then(Value::as_str)
            .filter(|value| matches!(*value, "LEFT" | "CENTER" | "RIGHT" | "JUSTIFIED"))
            .map(str::to_string);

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
            uri: String::new(),
            alignment,
        });
    }

    for uri in images {
        blocks.push(DocsBlock {
            kind: "image".to_string(),
            level: None,
            runs: Vec::new(),
            text: String::new(),
            ordered: false,
            rows: Vec::new(),
            uri,
            alignment: None,
        });
    }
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
    inline_objects: Option<&Value>,
    out: &mut String,
    cell_out: &mut String,
    editable: &mut bool,
) {
    if let Some(paragraph) = element.get("paragraph") {
        if let Some(elements) = paragraph.get("elements").and_then(Value::as_array) {
            for part in elements {
                if part.get("inlineObjectElement").is_some() {
                    if !matches!(image_from_part(part, inline_objects), Some((_, true))) {
                        *editable = false;
                    }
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
                                extract_cell_text(
                                    child,
                                    inline_objects,
                                    out,
                                    cell_out,
                                    editable,
                                );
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
                extract_cell_text(child, inline_objects, out, cell_out, editable);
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

        let blocks = vec![DocsBlock {
            kind: "paragraph".to_string(),
            level: None,
            runs: vec![DocsRun {
                text: "Neu".to_string(),
                bold: false,
                italic: false,
                underline: false,
                strike: false,
                link: String::new(),
            }],
            text: String::new(),
            ordered: false,
            rows: Vec::new(),
            uri: String::new(),
            alignment: None,
        }];
        let doc = block_on(update(&state, "doc1", &blocks)).unwrap();
        assert_eq!(doc.revision_id, "r2");
        let request = server.requests()[2].clone();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/docs/documents/doc1:batchUpdate");
        assert!(request.body.contains("deleteContentRange"));
        assert!(request.body.contains("\"endIndex\":12"));
        assert!(request.body.contains("\"text\":\"Neu\\n\""));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn update_preserves_styles_lists_links_alignment_and_images() {
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, DOC),
            MockResponse::json(200, r#"{"replies":[{}]}"#),
            MockResponse::json(200, DOC),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let run = |text: &str, bold: bool, italic: bool, link: &str| DocsRun {
            text: text.to_string(),
            bold,
            italic,
            underline: false,
            strike: false,
            link: link.to_string(),
        };
        let blocks = vec![
            DocsBlock {
                kind: "heading".to_string(),
                level: Some(1),
                runs: vec![run("Titel", false, false, "")],
                text: String::new(),
                ordered: false,
                rows: Vec::new(),
                uri: String::new(),
                alignment: Some("CENTER".to_string()),
            },
            DocsBlock {
                kind: "paragraph".to_string(),
                level: None,
                runs: vec![
                    run("Fett", true, false, ""),
                    run(" Link", false, true, "https://example.com"),
                ],
                text: String::new(),
                ordered: false,
                rows: Vec::new(),
                uri: String::new(),
                alignment: None,
            },
            DocsBlock {
                kind: "listItem".to_string(),
                level: None,
                runs: vec![run("Punkt", false, false, "")],
                text: String::new(),
                ordered: true,
                rows: Vec::new(),
                uri: String::new(),
                alignment: None,
            },
            DocsBlock {
                kind: "image".to_string(),
                level: None,
                runs: Vec::new(),
                text: String::new(),
                ordered: false,
                rows: Vec::new(),
                uri: "https://example.com/bild.png".to_string(),
                alignment: None,
            },
        ];
        block_on(update(&state, "doc1", &blocks)).unwrap();
        let body = server.requests()[2].body.clone();
        assert!(body.contains("HEADING_1"));
        assert!(body.contains("CENTER"));
        assert!(body.contains("\"bold\":true"));
        assert!(body.contains("\"italic\":true"));
        assert!(body.contains("https://example.com"));
        assert!(body.contains("NUMBERED_DECIMAL_ALPHA_ROMAN"));
        assert!(body.contains("insertInlineImage"));
        assert!(body.contains("https://example.com/bild.png"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn update_rejects_unsafe_links_and_image_addresses() {
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, DOC),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let bad_link = vec![DocsBlock {
            kind: "paragraph".to_string(),
            level: None,
            runs: vec![DocsRun {
                text: "x".to_string(),
                bold: false,
                italic: false,
                underline: false,
                strike: false,
                link: "javascript:alert(1)".to_string(),
            }],
            text: String::new(),
            ordered: false,
            rows: Vec::new(),
            uri: String::new(),
            alignment: None,
        }];
        assert_eq!(block_on(update(&state, "doc1", &bad_link)).unwrap_err().code, "doc_invalid");

        let server2 = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, DOC),
        ]);
        let store2 = Arc::new(MemoryStore::available());
        store2.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state2, dir2) = test_state(&server2, store2);
        let bad_image = vec![DocsBlock {
            kind: "image".to_string(),
            level: None,
            runs: Vec::new(),
            text: String::new(),
            ordered: false,
            rows: Vec::new(),
            uri: "file:///etc/passwd".to_string(),
            alignment: None,
        }];
        assert_eq!(block_on(update(&state2, "doc1", &bad_image)).unwrap_err().code, "doc_invalid");
        std::fs::remove_dir_all(dir).ok();
        std::fs::remove_dir_all(dir2).ok();
    }

    #[test]
    fn get_reads_links_alignment_and_fixed_images() {
        let with_image = r#"{
            "documentId":"doc4","title":"Bild",
            "inlineObjects":{"obj1":{"inlineObjectProperties":{"embeddedObject":{"imageProperties":{"sourceUri":"https://example.com/a.png"}}}}},
            "body":{"content":[
                {"endIndex":2},
                {"paragraph":{"paragraphStyle":{"alignment":"CENTER"},"elements":[{"textRun":{"content":"Linktext","textStyle":{"link":{"url":"https://example.com"}}}}]}},
                {"paragraph":{"elements":[{"inlineObjectElement":{"inlineObjectId":"obj1"}},{"textRun":{"content":"\n"}}]}}
            ]}
        }"#;
        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(200, with_image),
        ]);
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let (state, dir) = test_state(&server, store);

        let doc = block_on(get(&state, "doc4")).unwrap();
        assert!(doc.editable);
        assert_eq!(doc.blocks[0].alignment.as_deref(), Some("CENTER"));
        assert_eq!(doc.blocks[0].runs[0].link, "https://example.com");
        assert_eq!(doc.blocks[1].kind, "image");
        assert_eq!(doc.blocks[1].uri, "https://example.com/a.png");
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
