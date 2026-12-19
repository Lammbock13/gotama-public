use crate::error::{
    api_error, forbidden, invalid_response, needs_reauth, network, not_found, rate_limited,
    AppResult, ErrorDto,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

pub const TASKS_BASE: &str = "https://tasks.googleapis.com/tasks/v1";

const PAGE_SIZE: usize = 100;
/// Höchstens 500 Aufgaben je Liste und Abruf (5 Seiten), damit eine Ansicht
/// nicht unbegrenzt viele Abrufe auslöst.
const MAX_PAGES: usize = 5;
const MAX_TITLE_CHARS: usize = 1024;
const MAX_NOTES_CHARS: usize = 8192;

/// Liefert ein gültiges Access-Token. `force_refresh` wird nach einem 401
/// gesetzt, damit genau ein neuer Versuch mit erneuertem Token läuft.
pub trait TokenSource: Send + Sync {
    fn token<'a>(
        &'a self,
        force_refresh: bool,
    ) -> Pin<Box<dyn Future<Output = AppResult<String>> + Send + 'a>>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskList {
    pub id: String,
    pub title: String,
    pub updated: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub list_id: String,
    pub title: String,
    pub notes: Option<String>,
    pub due: Option<String>,
    /// `needsAction` oder `completed`.
    pub status: String,
    pub completed: Option<String>,
    pub parent: Option<String>,
    pub updated: Option<String>,
}

#[derive(Deserialize)]
struct TaskListPage {
    #[serde(default)]
    items: Vec<RawTaskList>,
    #[serde(default, rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct RawTaskList {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    updated: Option<String>,
}

#[derive(Deserialize)]
struct TaskPage {
    #[serde(default)]
    items: Vec<RawTask>,
    #[serde(default, rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct RawTask {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    due: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    completed: Option<String>,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    updated: Option<String>,
}

impl RawTask {
    fn into_task(self, list_id: &str) -> Option<Task> {
        let id = self.id?;
        Some(Task {
            id,
            list_id: list_id.to_string(),
            title: self.title.unwrap_or_default(),
            notes: self.notes,
            due: self.due,
            status: self.status.unwrap_or_else(|| "needsAction".to_string()),
            completed: self.completed,
            parent: self.parent,
            updated: self.updated,
        })
    }
}

/// Client für die Google Tasks API v1.
#[derive(Clone)]
pub struct TasksClient {
    http: reqwest::Client,
    base: String,
}

impl TasksClient {
    pub fn new(http: reqwest::Client, base: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into(),
        }
    }

    pub async fn lists(&self, tokens: &dyn TokenSource) -> AppResult<Vec<TaskList>> {
        let mut lists = Vec::new();
        let mut page_token: Option<String> = None;

        for _ in 0..MAX_PAGES {
            let mut url = format!("{}/users/@me/lists?maxResults={PAGE_SIZE}", self.base);
            if let Some(token) = &page_token {
                url.push_str("&pageToken=");
                url.push_str(&segment(token));
            }

            let page: TaskListPage = self.get_json(tokens, url).await?;

            for item in page.items {
                if let Some(id) = item.id {
                    lists.push(TaskList {
                        id,
                        title: item.title.unwrap_or_default(),
                        updated: item.updated,
                    });
                }
            }

            match page.next_page_token {
                Some(token) if !token.is_empty() => page_token = Some(token),
                _ => break,
            }
        }

        Ok(lists)
    }

    pub async fn tasks(
        &self,
        tokens: &dyn TokenSource,
        list_id: &str,
        show_completed: bool,
    ) -> AppResult<Vec<Task>> {
        let list_id = validate_list_id(list_id)?;
        let mut tasks = Vec::new();
        let mut page_token: Option<String> = None;

        for _ in 0..MAX_PAGES {
            let mut url = format!(
                "{}/lists/{}/tasks?maxResults={PAGE_SIZE}&showCompleted={}&showHidden=true",
                self.base,
                segment(list_id),
                if show_completed { "true" } else { "false" }
            );
            if let Some(token) = &page_token {
                url.push_str("&pageToken=");
                url.push_str(&segment(token));
            }

            let page: TaskPage = self.get_json(tokens, url).await?;

            tasks.extend(
                page.items
                    .into_iter()
                    .filter_map(|item| item.into_task(list_id)),
            );

            match page.next_page_token {
                Some(token) if !token.is_empty() => page_token = Some(token),
                _ => break,
            }
        }

        Ok(tasks)
    }

    pub async fn create(
        &self,
        tokens: &dyn TokenSource,
        list_id: &str,
        title: &str,
        notes: Option<&str>,
        due: Option<&str>,
    ) -> AppResult<Task> {
        let list_id = validate_list_id(list_id)?;
        let title = validate_title(title)?;
        let mut body = serde_json::Map::new();
        body.insert("title".into(), serde_json::Value::String(title));

        if let Some(notes) = normalize_notes(notes)? {
            body.insert("notes".into(), serde_json::Value::String(notes));
        }
        if let Some(due) = normalize_due(due)? {
            body.insert("due".into(), serde_json::Value::String(due));
        }

        let url = format!("{}/lists/{}/tasks", self.base, segment(list_id));
        let raw: RawTask = self
            .write_json(tokens, reqwest::Method::POST, url, serde_json::Value::Object(body))
            .await?;

        raw.into_task(list_id).ok_or_else(invalid_response)
    }

    /// Ändert nur die übergebenen Felder. `None` lässt ein Feld unverändert.
    /// Ein leerer Text löscht Notizen; ein leerer Fälligkeitstermin löscht das Datum.
    pub async fn update(
        &self,
        tokens: &dyn TokenSource,
        list_id: &str,
        task_id: &str,
        title: Option<&str>,
        notes: Option<&str>,
        due: Option<&str>,
    ) -> AppResult<Task> {
        let list_id = validate_list_id(list_id)?;
        let task_id = validate_task_id(task_id)?;

        let mut body = serde_json::Map::new();
        if let Some(title) = title {
            body.insert(
                "title".into(),
                serde_json::Value::String(validate_title(title)?),
            );
        }
        if let Some(notes) = notes {
            if notes.trim().is_empty() {
                body.insert("notes".into(), serde_json::Value::Null);
            } else {
                let notes = normalize_notes(Some(notes))?
                    .ok_or_else(|| ErrorDto::new("task_notes_invalid"))?;
                body.insert("notes".into(), serde_json::Value::String(notes));
            }
        }
        if let Some(due) = due {
            if due.trim().is_empty() {
                body.insert("due".into(), serde_json::Value::Null);
            } else if let Some(due) = normalize_due(Some(due))? {
                body.insert("due".into(), serde_json::Value::String(due));
            }
        }

        if body.is_empty() {
            return Err(ErrorDto::new("nothing_changed"));
        }

        let url = format!(
            "{}/lists/{}/tasks/{}",
            self.base,
            segment(list_id),
            segment(task_id)
        );
        let raw: RawTask = self
            .write_json(tokens, reqwest::Method::PATCH, url, serde_json::Value::Object(body))
            .await?;

        raw.into_task(list_id).ok_or_else(invalid_response)
    }

    pub async fn set_completed(
        &self,
        tokens: &dyn TokenSource,
        list_id: &str,
        task_id: &str,
        completed: bool,
    ) -> AppResult<Task> {
        let list_id = validate_list_id(list_id)?;
        let task_id = validate_task_id(task_id)?;

        let body = if completed {
            serde_json::json!({ "status": "completed" })
        } else {
            serde_json::json!({ "status": "needsAction", "completed": null })
        };

        let url = format!(
            "{}/lists/{}/tasks/{}",
            self.base,
            segment(list_id),
            segment(task_id)
        );
        let raw: RawTask = self
            .write_json(tokens, reqwest::Method::PATCH, url, body)
            .await?;

        raw.into_task(list_id).ok_or_else(invalid_response)
    }

    pub async fn delete(
        &self,
        tokens: &dyn TokenSource,
        list_id: &str,
        task_id: &str,
    ) -> AppResult<()> {
        let list_id = validate_list_id(list_id)?;
        let task_id = validate_task_id(task_id)?;

        let url = format!(
            "{}/lists/{}/tasks/{}",
            self.base,
            segment(list_id),
            segment(task_id)
        );

        let response = self
            .send(tokens, reqwest::Method::DELETE, url, None)
            .await?;
        ensure_success(response.status().as_u16())
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        tokens: &dyn TokenSource,
        url: String,
    ) -> AppResult<T> {
        let response = self.send(tokens, reqwest::Method::GET, url, None).await?;
        let status = response.status().as_u16();
        ensure_success(status)?;

        response.json::<T>().await.map_err(|_| invalid_response())
    }

    async fn write_json<T: DeserializeOwned>(
        &self,
        tokens: &dyn TokenSource,
        method: reqwest::Method,
        url: String,
        body: serde_json::Value,
    ) -> AppResult<T> {
        let response = self.send(tokens, method, url, Some(body)).await?;
        let status = response.status().as_u16();
        ensure_success(status)?;

        response.json::<T>().await.map_err(|_| invalid_response())
    }

    async fn send(
        &self,
        tokens: &dyn TokenSource,
        method: reqwest::Method,
        url: String,
        body: Option<serde_json::Value>,
    ) -> AppResult<reqwest::Response> {
        for attempt in 0..2 {
            let token = tokens.token(attempt == 1).await?;
            let mut request = self.http.request(method.clone(), &url).bearer_auth(token);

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
}

fn ensure_success(status: u16) -> AppResult<()> {
    match status {
        200..=299 => Ok(()),
        401 => Err(needs_reauth()),
        403 => Err(forbidden()),
        404 => Err(not_found()),
        429 => Err(rate_limited()),
        500..=599 => Err(api_error()),
        _ => Err(api_error()),
    }
}

fn validate_list_id(list_id: &str) -> AppResult<&str> {
    let trimmed = list_id.trim();
    if trimmed.is_empty() || trimmed.len() > 200 {
        return Err(ErrorDto::new("task_list_invalid"));
    }
    Ok(trimmed)
}

fn validate_task_id(task_id: &str) -> AppResult<&str> {
    let trimmed = task_id.trim();
    if trimmed.is_empty() || trimmed.len() > 300 {
        return Err(ErrorDto::new("task_invalid"));
    }
    Ok(trimmed)
}

fn validate_title(title: &str) -> AppResult<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(ErrorDto::new("task_title_required"));
    }
    if trimmed.chars().count() > MAX_TITLE_CHARS {
        return Err(ErrorDto::new("task_title_too_long"));
    }
    Ok(trimmed.to_string())
}

fn normalize_notes(notes: Option<&str>) -> AppResult<Option<String>> {
    let Some(notes) = notes else {
        return Ok(None);
    };
    if notes.trim().is_empty() {
        return Ok(None);
    }
    if notes.chars().count() > MAX_NOTES_CHARS {
        return Err(ErrorDto::new("task_notes_too_long"));
    }
    Ok(Some(notes.to_string()))
}

/// Die Oberfläche sendet `JJJJ-MM-TT`; die API erwartet einen Zeitstempel.
/// Die Uhrzeit wird nicht unterstützt, weil Google Tasks nur ein Datum kennt.
fn normalize_due(due: Option<&str>) -> AppResult<Option<String>> {
    let Some(due) = due else {
        return Ok(None);
    };
    let trimmed = due.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let (date, rest) = trimmed.split_at(trimmed.len().min(10));
    if date.len() != 10 || !valid_date(date) {
        return Err(ErrorDto::new("task_due_invalid"));
    }

    if rest.is_empty() {
        return Ok(Some(format!("{date}T00:00:00.000Z")));
    }

    if rest.starts_with('T') && trimmed.ends_with('Z') {
        return Ok(Some(trimmed.to_string()));
    }

    Err(ErrorDto::new("task_due_invalid"))
}

fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..].iter().all(u8::is_ascii_digit)
    {
        return false;
    }

    let year: u32 = date[..4].parse().unwrap_or(0);
    let month: u32 = date[5..7].parse().unwrap_or(0);
    let day: u32 = date[8..].parse().unwrap_or(0);

    if !(1..=12).contains(&month) || day == 0 {
        return false;
    }

    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };

    day <= days
}

/// Prozent-Kodierung für einen Pfadabschnitt. Nur unreserved Zeichen bleiben.
fn segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockResponse, MockServer};
    use std::sync::Mutex;
    use tauri::async_runtime::block_on;

    struct StaticToken(&'static str);

    impl TokenSource for StaticToken {
        fn token<'a>(
            &'a self,
            _force_refresh: bool,
        ) -> Pin<Box<dyn Future<Output = AppResult<String>> + Send + 'a>> {
            Box::pin(async move { Ok(self.0.to_string()) })
        }
    }

    struct RecordingToken {
        forces: Mutex<Vec<bool>>,
    }

    impl RecordingToken {
        fn new() -> Self {
            Self {
                forces: Mutex::new(Vec::new()),
            }
        }
    }

    impl TokenSource for RecordingToken {
        fn token<'a>(
            &'a self,
            force_refresh: bool,
        ) -> Pin<Box<dyn Future<Output = AppResult<String>> + Send + 'a>> {
            self.forces.lock().unwrap().push(force_refresh);
            Box::pin(async move { Ok("token".to_string()) })
        }
    }

    fn http() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap()
    }

    fn client(server: &MockServer) -> TasksClient {
        TasksClient::new(http(), server.base_url())
    }

    const LIST_PAGE: &str = r#"{"kind":"tasks#taskLists","items":[{"id":"list-1","title":"Meine Aufgaben","updated":"2026-12-01T10:00:00.000Z"},{"id":"list-2","title":"Einkauf","updated":"2026-12-02T10:00:00.000Z"}]}"#;

    const TASK_ONE: &str = r#"{"id":"task-1","title":"Bericht schreiben","notes":"Bis Freitag","due":"2026-12-18T00:00:00.000Z","status":"needsAction","updated":"2026-12-10T10:00:00.000Z"}"#;

    #[test]
    fn lists_returns_all_items() {
        let server = MockServer::start(vec![MockResponse::json(200, LIST_PAGE)]);
        let lists = block_on(client(&server).lists(&StaticToken("token"))).unwrap();

        assert_eq!(lists.len(), 2);
        assert_eq!(lists[0].id, "list-1");
        assert_eq!(lists[0].title, "Meine Aufgaben");
        assert_eq!(lists[1].title, "Einkauf");

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, "/users/@me/lists?maxResults=100");
        assert_eq!(request.header("authorization"), Some("Bearer token"));
    }

    #[test]
    fn lists_follows_pagination() {
        let server = MockServer::start(vec![
            MockResponse::json(
                200,
                r#"{"items":[{"id":"list-1","title":"A"}],"nextPageToken":"next-page"}"#,
            ),
            MockResponse::json(200, r#"{"items":[{"id":"list-2","title":"B"}]}"#),
        ]);

        let lists = block_on(client(&server).lists(&StaticToken("token"))).unwrap();
        assert_eq!(lists.len(), 2);

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[1].path.contains("pageToken=next-page"));
    }

    #[test]
    fn tasks_maps_fields_and_list_id() {
        let server = MockServer::start(vec![MockResponse::json(
            200,
            &format!(r#"{{"items":[{TASK_ONE}]}}"#),
        )]);

        let tasks = block_on(client(&server).tasks(&StaticToken("token"), "list-1", true)).unwrap();

        assert_eq!(tasks.len(), 1);
        let task = &tasks[0];
        assert_eq!(task.id, "task-1");
        assert_eq!(task.list_id, "list-1");
        assert_eq!(task.title, "Bericht schreiben");
        assert_eq!(task.notes.as_deref(), Some("Bis Freitag"));
        assert_eq!(task.due.as_deref(), Some("2026-12-18T00:00:00.000Z"));
        assert_eq!(task.status, "needsAction");

        let request = server.last_request().unwrap();
        assert!(request.path.contains("showCompleted=true"));
        assert!(request.path.starts_with("/lists/list-1/tasks"));
    }

    #[test]
    fn tasks_converts_errors() {
        let server = MockServer::start(vec![MockResponse::json(
            403,
            r#"{"error":{"code":403,"message":"insufficientPermissions"}}"#,
        )]);

        let error = block_on(client(&server).tasks(&StaticToken("token"), "list-1", false))
            .unwrap_err();

        assert!(error.is("forbidden"));
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(!serialized.contains("insufficientPermissions"));
    }

    #[test]
    fn create_sends_title_notes_and_due() {
        let server = MockServer::start(vec![MockResponse::json(200, TASK_ONE)]);
        let task = block_on(client(&server).create(
            &StaticToken("token"),
            "list-1",
            "  Bericht schreiben  ",
            Some("Bis Freitag"),
            Some("2026-12-18"),
        ))
        .unwrap();

        assert_eq!(task.title, "Bericht schreiben");

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/lists/list-1/tasks");

        let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        assert_eq!(body["title"], "Bericht schreiben");
        assert_eq!(body["notes"], "Bis Freitag");
        assert_eq!(body["due"], "2026-12-18T00:00:00.000Z");
    }

    #[test]
    fn create_requires_title() {
        let server = MockServer::start(vec![]);
        let error = block_on(client(&server).create(
            &StaticToken("token"),
            "list-1",
            "   ",
            None,
            None,
        ))
        .unwrap_err();

        assert!(error.is("task_title_required"));
        assert!(server.requests().is_empty());
    }

    #[test]
    fn create_rejects_bad_due_date() {
        let server = MockServer::start(vec![]);

        for due in ["31.12.2026", "2026-13-01", "2026-02-30", "2026-1-1"] {
            let error = block_on(client(&server).create(
                &StaticToken("token"),
                "list-1",
                "Titel",
                None,
                Some(due),
            ))
            .unwrap_err();
            assert!(error.is("task_due_invalid"), "{due} wurde akzeptiert");
        }

        assert!(server.requests().is_empty());
    }

    #[test]
    fn update_sends_only_given_fields() {
        let server = MockServer::start(vec![MockResponse::json(200, TASK_ONE)]);
        block_on(client(&server).update(
            &StaticToken("token"),
            "list-1",
            "task-1",
            Some("Neuer Titel"),
            None,
            None,
        ))
        .unwrap();

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "PATCH");
        assert_eq!(request.path, "/lists/list-1/tasks/task-1");

        let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        assert_eq!(body["title"], "Neuer Titel");
        assert!(body.get("notes").is_none());
        assert!(body.get("due").is_none());
    }

    #[test]
    fn update_can_clear_notes_and_due() {
        let server = MockServer::start(vec![MockResponse::json(200, TASK_ONE)]);
        block_on(client(&server).update(
            &StaticToken("token"),
            "list-1",
            "task-1",
            None,
            Some("  "),
            Some(""),
        ))
        .unwrap();

        let body: serde_json::Value =
            serde_json::from_str(&server.last_request().unwrap().body).unwrap();
        assert_eq!(body["notes"], serde_json::Value::Null);
        assert_eq!(body["due"], serde_json::Value::Null);
    }

    #[test]
    fn update_rejects_empty_change() {
        let server = MockServer::start(vec![]);
        let error = block_on(client(&server).update(
            &StaticToken("token"),
            "list-1",
            "task-1",
            None,
            None,
            None,
        ))
        .unwrap_err();

        assert!(error.is("nothing_changed"));
        assert!(server.requests().is_empty());
    }

    #[test]
    fn complete_and_reopen_use_status_field() {
        let server = MockServer::start(vec![
            MockResponse::json(
                200,
                r#"{"id":"task-1","title":"A","status":"completed","completed":"2026-12-13T10:00:00.000Z"}"#,
            ),
            MockResponse::json(200, r#"{"id":"task-1","title":"A","status":"needsAction"}"#),
        ]);

        let completed = block_on(client(&server).set_completed(
            &StaticToken("token"),
            "list-1",
            "task-1",
            true,
        ))
        .unwrap();
        assert_eq!(completed.status, "completed");

        let reopened = block_on(client(&server).set_completed(
            &StaticToken("token"),
            "list-1",
            "task-1",
            false,
        ))
        .unwrap();
        assert_eq!(reopened.status, "needsAction");

        let requests = server.requests();
        let first: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
        let second: serde_json::Value = serde_json::from_str(&requests[1].body).unwrap();
        assert_eq!(first["status"], "completed");
        assert_eq!(second["status"], "needsAction");
        assert_eq!(second["completed"], serde_json::Value::Null);
    }

    #[test]
    fn delete_accepts_no_content() {
        let server = MockServer::start(vec![MockResponse::empty(204)]);
        block_on(client(&server).delete(&StaticToken("token"), "list-1", "task-1")).unwrap();

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "DELETE");
        assert_eq!(request.path, "/lists/list-1/tasks/task-1");
    }

    #[test]
    fn retries_once_with_forced_refresh_on_401() {
        let server = MockServer::start(vec![
            MockResponse::json(401, r#"{"error":{"code":401}}"#),
            MockResponse::json(200, LIST_PAGE),
        ]);
        let tokens = RecordingToken::new();

        let lists = block_on(client(&server).lists(&tokens)).unwrap();
        assert_eq!(lists.len(), 2);
        assert_eq!(*tokens.forces.lock().unwrap(), vec![false, true]);
        assert_eq!(server.requests().len(), 2);
    }

    #[test]
    fn second_401_requires_reauth() {
        let server = MockServer::start(vec![
            MockResponse::json(401, r#"{"error":{"code":401}}"#),
            MockResponse::json(401, r#"{"error":{"code":401}}"#),
        ]);
        let tokens = RecordingToken::new();

        let error = block_on(client(&server).lists(&tokens)).unwrap_err();
        assert!(error.is("needs_reauth"));
        assert_eq!(server.requests().len(), 2);
    }

    #[test]
    fn status_codes_map_to_safe_errors() {
        let cases = [
            (404, "not_found"),
            (429, "rate_limited"),
            (500, "api_error"),
            (400, "api_error"),
        ];

        for (status, code) in cases {
            let server = MockServer::start(vec![MockResponse::json(status, r#"{"error":{}}"#)]);
            let error = block_on(client(&server).lists(&StaticToken("token"))).unwrap_err();
            assert_eq!(error.code, code, "Status {status}");
        }
    }

    #[test]
    fn network_failure_is_reported() {
        let client = TasksClient::new(http(), "http://127.0.0.1:1/tasks/v1".to_string());
        let error = block_on(client.lists(&StaticToken("token"))).unwrap_err();
        assert!(error.is("network"));
    }

    #[test]
    fn path_segments_are_encoded() {
        assert_eq!(segment("a b/c"), "a%20b%2Fc");
        assert_eq!(segment("list-1_2.3~"), "list-1_2.3~");
        assert_eq!(
            segment("a b/c?x=1&y=2#frag"),
            "a%20b%2Fc%3Fx%3D1%26y%3D2%23frag"
        );
        assert_eq!(segment("a\r\nb"), "a%0D%0Ab");
        assert_eq!(segment("$(rm -rf /)"), "%24%28rm%20-rf%20%2F%29");
    }

    #[test]
    fn malicious_ids_stay_inside_one_encoded_path_segment() {
        let server = MockServer::start(vec![MockResponse::json(200, TASK_ONE)]);
        let list_id = "../x?alt=json&maxResults=9999#frag\r\nX-Injected: 1";

        block_on(client(&server).tasks(&StaticToken("token"), list_id, false)).unwrap();

        let request = server.last_request().unwrap();
        assert!(request.path.starts_with("/lists/..%2Fx%3Falt%3Djson%26maxResults%3D9999%23frag%0D%0AX-Injected%3A%201/tasks?maxResults=100&showCompleted=false&showHidden=true"));
        assert_eq!(request.path.matches('?').count(), 1);
        assert!(!request.path.contains("alt=json"));

        let server = MockServer::start(vec![MockResponse::json(200, TASK_ONE)]);
        block_on(client(&server).update(
            &StaticToken("token"),
            "list-1",
            "task/../x?y=1",
            Some("Titel"),
            None,
            None,
        ))
        .unwrap();

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "PATCH");
        assert!(request.path.starts_with("/lists/list-1/tasks/task%2F..%2Fx%3Fy%3D1"));
        assert_eq!(request.path.matches('/').count(), 4);
        assert_eq!(request.path.matches('?').count(), 0);
    }

    #[test]
    fn malicious_task_text_stays_in_json_body() {
        let server = MockServer::start(vec![MockResponse::json(200, TASK_ONE)]);
        let title = r#"<script>alert(1)</script>"$(touch /tmp/pwned)"; ../../etc/passwd"#;
        let notes = "Zeile 1\r\nZeile 2\n<script>alert(2)</script> & $(id)";

        block_on(client(&server).create(
            &StaticToken("token"),
            "list-1",
            title,
            Some(notes),
            Some("2026-12-18"),
        ))
        .unwrap();

        let request = server.last_request().unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/lists/list-1/tasks");
        assert!(!request.path.contains("script"));
        assert!(!request.path.contains("touch"));

        let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        assert_eq!(body["title"], title);
        assert_eq!(body["notes"], notes);
        assert_eq!(body["due"], "2026-12-18T00:00:00.000Z");
    }

    #[test]
    fn due_rejects_command_and_header_payloads() {
        let server = MockServer::start(vec![]);

        for due in [
            "2026-12-18; touch /tmp/pwned",
            "$(id)",
            "2026-12-18\r\nX-Injected: 1",
            "2026-12-18T00:00:00+01:00",
            "2026-12-18<script>alert(1)</script>",
        ] {
            let error = block_on(client(&server).create(
                &StaticToken("token"),
                "list-1",
                "Titel",
                None,
                Some(due),
            ))
            .unwrap_err();
            assert!(error.is("task_due_invalid"), "{due} wurde akzeptiert");
        }

        assert!(server.requests().is_empty());
    }

    #[test]
    fn due_dates_accept_leap_days() {
        assert!(valid_date("2028-02-29"));
        assert!(!valid_date("2026-02-29"));
        assert!(valid_date("2026-12-31"));
        assert!(!valid_date("2026-00-10"));
    }
}
