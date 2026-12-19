//! Kalender: alle Kalender und Termine im gewählten Zeitraum.

use crate::error::{AppResult, ErrorDto};
use crate::google::{encode_segment, get_json, send_json, valid_timestamp};
use crate::state::AppState;
use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CALENDAR_BASE: &str = "https://www.googleapis.com/calendar/v3";
const EVENT_LIMIT: usize = 10;
const RANGE_LIMIT: usize = 250;
const MAX_CALENDAR_PAGES: usize = 4;
/// Höchstens so viele Kalender werden gleichzeitig geladen.
const CALENDAR_CONCURRENCY: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub id: String,
    pub summary: String,
    pub primary: bool,
    pub background_color: Option<String>,
    pub foreground_color: Option<String>,
    pub access_role: Option<String>,
    pub selected: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEventItem {
    pub id: String,
    pub title: String,
    pub start: String,
    pub end: Option<String>,
    pub all_day: bool,
    pub location: Option<String>,
    pub description: Option<String>,
    pub calendar_id: String,
    pub calendar_title: String,
    pub color: Option<String>,
    #[serde(default)]
    pub event_type: Option<String>,
}

/// Eingabe für einen neuen Termin. `start`/`end` sind bei ganztägigen Terminen
/// Datumswerte (YYYY-MM-DD, Ende exklusiv) und sonst RFC-3339-Zeitstempel.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCalendarEvent {
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CalendarList {
    #[serde(default)]
    items: Vec<CalendarEvent>,
    #[serde(default, rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CalendarInfoList {
    #[serde(default)]
    items: Vec<RawCalendarInfo>,
}

#[derive(Debug, Deserialize)]
struct RawCalendarInfo {
    #[serde(default)]
    id: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    primary: bool,
    #[serde(default, rename = "backgroundColor")]
    background_color: Option<String>,
    #[serde(default, rename = "foregroundColor")]
    foreground_color: Option<String>,
    #[serde(default, rename = "accessRole")]
    access_role: Option<String>,
    #[serde(default)]
    selected: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct CalendarEvent {
    #[serde(default)]
    id: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    start: EventTime,
    #[serde(default)]
    end: EventTime,
    #[serde(default)]
    location: Option<String>,
    #[serde(default, rename = "eventType")]
    event_type: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct EventTime {
    #[serde(default, rename = "dateTime")]
    date_time: Option<String>,
    #[serde(default)]
    date: Option<String>,
}

/// Baut die feste Termin-URL und kodiert den Zeitstempel als Abfragewert.
fn events_url(base: &str, time_min: &str) -> String {
    // Das Pluszeichen der Zeitzone muss als %2B in die URL, sonst liest
    // Google ein Leerzeichen und lehnt den Zeitstempel ab.
    let time_min = url::form_urlencoded::byte_serialize(time_min.as_bytes()).collect::<String>();
    format!(
        "{base}/calendars/primary/events?maxResults={EVENT_LIMIT}&singleEvents=true&orderBy=startTime&timeMin={time_min}"
    )
}

pub async fn events(state: &AppState) -> AppResult<Vec<CalendarEventItem>> {
    let url = events_url(state.calendar_base(), &now_rfc3339());
    let list: CalendarList = get_json(state, &url).await?;

    Ok(list
        .items
        .into_iter()
        .map(|event| map_event(event, "primary", "", None))
        .collect())
}

/// Alle Kalender des Kontos, auch freigegebene und sekundäre.
pub async fn calendars(state: &AppState) -> AppResult<Vec<CalendarInfo>> {
    let url = format!(
        "{}/users/me/calendarList?minAccessRole=reader&fields=items(id,summary,primary,backgroundColor,foregroundColor,accessRole,selected)",
        state.calendar_base()
    );
    let list: CalendarInfoList = get_json(state, &url).await?;

    Ok(list
        .items
        .into_iter()
        .filter(|item| !item.id.trim().is_empty())
        .map(|item| CalendarInfo {
            id: item.id,
            summary: item.summary,
            primary: item.primary,
            background_color: item.background_color,
            foreground_color: item.foreground_color,
            access_role: item.access_role,
            selected: item.selected,
        })
        .collect())
}

/// Termine aller gewählten Kalender in einem Zeitraum.
pub async fn range(
    state: &AppState,
    time_min: &str,
    time_max: &str,
    calendar_ids: &[String],
) -> AppResult<Vec<CalendarEventItem>> {
    if !valid_timestamp(time_min) || !valid_timestamp(time_max) {
        return Err(ErrorDto::new("calendar_range_invalid"));
    }
    if calendar_ids.is_empty() {
        return Ok(Vec::new());
    }
    if calendar_ids.len() > 50 {
        return Err(ErrorDto::new("calendar_range_invalid"));
    }

    let mut ids: Vec<String> = Vec::with_capacity(calendar_ids.len());
    for calendar_id in calendar_ids {
        let trimmed = calendar_id.trim();
        if trimmed.is_empty() || trimmed.len() > 300 || trimmed.chars().any(char::is_control) {
            return Err(ErrorDto::new("calendar_range_invalid"));
        }
        ids.push(trimmed.to_string());
    }

    // Die Kalenderliste kommt aus dem lokalen Cache oder wird einmal geladen.
    let cached_calendars: Vec<CalendarInfo> = state
        .cache_get("calendars", "default")
        .and_then(|(json, _)| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    let calendars_info = if cached_calendars.is_empty() {
        calendars(state).await.unwrap_or_default()
    } else {
        cached_calendars
    };

    let results: Vec<AppResult<Vec<CalendarEventItem>>> = stream::iter(ids.into_iter())
        .map(|trimmed| {
            let calendars_info = &calendars_info;
            async move {
                let info = calendars_info.iter().find(|entry| entry.id == trimmed);
                let title = info.map(|entry| entry.summary.clone()).unwrap_or_default();
                let color = info.and_then(|entry| entry.background_color.clone());
                let mut events_out = Vec::new();

                let mut page_token: Option<String> = None;
                for _ in 0..MAX_CALENDAR_PAGES {
                    let query = {
                        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                        serializer.append_pair("maxResults", &RANGE_LIMIT.to_string());
                        serializer.append_pair("singleEvents", "true");
                        serializer.append_pair("orderBy", "startTime");
                        serializer.append_pair("timeMin", time_min);
                        serializer.append_pair("timeMax", time_max);
                        serializer.append_pair(
                            "fields",
                            "nextPageToken,items(id,summary,description,start,end,location,status,eventType)",
                        );
                        if let Some(token) = &page_token {
                            serializer.append_pair("pageToken", token);
                        }
                        serializer.finish()
                    };
                    let url = format!(
                        "{}/calendars/{}/events?{query}",
                        state.calendar_base(),
                        encode_segment(&trimmed)
                    );
                    let page: CalendarList = get_json(state, &url).await?;
                    events_out.extend(
                        page.items
                            .into_iter()
                            .map(|event| map_event(event, &trimmed, &title, color.clone())),
                    );
                    match page.next_page_token {
                        Some(token) if !token.is_empty() => page_token = Some(token),
                        _ => break,
                    }
                }
                Ok(events_out)
            }
        })
        .buffer_unordered(CALENDAR_CONCURRENCY)
        .collect()
        .await;

    let mut events_out = Vec::new();
    for result in results {
        events_out.extend(result?);
    }
    events_out.sort_by(|left, right| left.start.cmp(&right.start));
    Ok(events_out)
}

fn map_event(
    event: CalendarEvent,
    calendar_id: &str,
    calendar_title: &str,
    color: Option<String>,
) -> CalendarEventItem {
    let all_day = event.start.date_time.is_none() && event.start.date.is_some();
    CalendarEventItem {
        id: event.id,
        title: event.summary.unwrap_or_else(|| "Ohne Titel".to_string()),
        start: event
            .start
            .date_time
            .or(event.start.date)
            .unwrap_or_default(),
        end: event.end.date_time.or(event.end.date),
        all_day,
        location: event.location,
        description: event.description,
        calendar_id: calendar_id.to_string(),
        calendar_title: calendar_title.to_string(),
        color,
        event_type: event.event_type,
    }
}

fn valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

/// Legt einen Termin im gewählten Kalender an und gibt ihn zurück.
pub async fn create(
    state: &AppState,
    calendar_id: &str,
    input: NewCalendarEvent,
) -> AppResult<CalendarEventItem> {
    let calendar_id = calendar_id.trim();
    if calendar_id.is_empty()
        || calendar_id.len() > 300
        || calendar_id.chars().any(char::is_control)
    {
        return Err(ErrorDto::new("calendar_event_invalid"));
    }
    let title = input.title.trim().to_string();
    if title.is_empty() || title.len() > 500 || title.chars().any(char::is_control) {
        return Err(ErrorDto::new("calendar_event_invalid"));
    }
    let description = input.description.unwrap_or_default().trim().to_string();
    if description.len() > 8192 {
        return Err(ErrorDto::new("calendar_event_invalid"));
    }
    let location = input.location.unwrap_or_default().trim().to_string();
    if location.len() > 500 {
        return Err(ErrorDto::new("calendar_event_invalid"));
    }
    let start = input.start.trim().to_string();
    let end = input.end.trim().to_string();
    let (start_value, end_value) = if input.all_day {
        if !valid_date(&start) || !valid_date(&end) || end <= start {
            return Err(ErrorDto::new("calendar_event_invalid"));
        }
        (
            serde_json::json!({ "date": start }),
            serde_json::json!({ "date": end }),
        )
    } else {
        if !valid_timestamp(&start) || !valid_timestamp(&end) || start == end {
            return Err(ErrorDto::new("calendar_event_invalid"));
        }
        if start.ends_with('Z') && end.ends_with('Z') && end <= start {
            return Err(ErrorDto::new("calendar_event_invalid"));
        }
        (
            serde_json::json!({ "dateTime": start }),
            serde_json::json!({ "dateTime": end }),
        )
    };

    let mut body = serde_json::json!({
        "summary": title,
        "start": start_value,
        "end": end_value,
    });
    if let Some(object) = body.as_object_mut() {
        if !description.is_empty() {
            object.insert("description".to_string(), serde_json::json!(description));
        }
        if !location.is_empty() {
            object.insert("location".to_string(), serde_json::json!(location));
        }
    }

    let url = format!(
        "{}/calendars/{}/events",
        state.calendar_base(),
        encode_segment(calendar_id)
    );
    let created: CalendarEvent = send_json(state, reqwest::Method::POST, &url, body).await?;

    let cached_calendars: Vec<CalendarInfo> = state
        .cache_get("calendars", "default")
        .and_then(|(json, _)| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    let info = cached_calendars.iter().find(|entry| entry.id == calendar_id);
    let calendar_title = info.map(|entry| entry.summary.clone()).unwrap_or_default();
    let color = info.and_then(|entry| entry.background_color.clone());

    Ok(map_event(created, calendar_id, &calendar_title, color))
}

/// RFC-3339 in UTC ohne zusätzliche Datumsbibliothek.
fn now_rfc3339() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        (rest % 3_600) / 60,
        rest % 60
    )
}

/// Umrechnung Tage seit 1970-01-01 in ein Kalenderdatum.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { year + 1 } else { year };

    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_converts_to_1970() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn known_date_converts() {
        assert_eq!(civil_from_days(20_800), (2026, 12, 13));
    }

    #[test]
    fn timestamp_has_rfc3339_shape() {
        let value = now_rfc3339();
        assert_eq!(value.len(), 20);
        assert!(value.ends_with('Z'));
        assert_eq!(&value[4..5], "-");
        assert_eq!(&value[10..11], "T");
    }

    #[test]
    fn time_query_is_encoded_against_injection() {
        let url = events_url(
            "https://www.googleapis.com/calendar/v3",
            "2026-12-16T10:00:00+01:00&maxResults=999\r\nX-Injected: 1",
        );

        assert!(url.contains(
            "timeMin=2026-12-16T10%3A00%3A00%2B01%3A00%26maxResults%3D999%0D%0AX-Injected%3A"
        ));
        assert!(!url.contains("&maxResults=999"));
        assert!(!url.contains("\r"));
        assert!(!url.contains("\n"));
        assert_eq!(url.matches('&').count(), 3);
        assert_eq!(url.matches('?').count(), 1);
    }

    #[test]
    fn events_use_fixed_path_and_keep_metadata_as_plain_data() {
        use crate::oauth::client_config::ClientConfig;
        use crate::secrets::{MemoryStore, TokenStore, ACCOUNT_KEY};
        use crate::state::AppState;
        use crate::test_support::{MockResponse, MockServer};
        use std::sync::Arc;
        use std::time::Duration;
        use tauri::async_runtime::block_on;

        let server = MockServer::start(vec![
            MockResponse::json(
                200,
                r#"{"access_token":"access-1","expires_in":3599,"token_type":"Bearer"}"#,
            ),
            MockResponse::json(
                200,
                r#"{"items":[{"id":"event-1","summary":"<img src=x onerror=alert(1)>","start":{"dateTime":"2026-12-17T09:00:00+01:00"},"end":{"dateTime":"2026-12-17T10:00:00+01:00"},"location":"../../etc/passwd; $(id)"},{"id":"event-2","summary":"Ganztägig","start":{"date":"2026-12-18"}}]}"#,
            ),
        ]);
        let dir = std::env::temp_dir().join(format!(
            "gotama-calendar-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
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

        let events = block_on(events(&state)).unwrap();

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].title, "<img src=x onerror=alert(1)>");
        assert_eq!(events[0].location.as_deref(), Some("../../etc/passwd; $(id)"));
        assert!(!events[0].all_day);
        assert!(events[1].all_day);
        assert_eq!(events[1].title, "Ganztägig");

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        let path = &requests[1].path;
        assert!(path.starts_with(
            "/calendar/calendars/primary/events?maxResults=10&singleEvents=true&orderBy=startTime&timeMin="
        ));
        assert_eq!(path.matches('?').count(), 1);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn range_uses_all_calendars_and_encodes_ids() {
        use crate::oauth::client_config::ClientConfig;
        use crate::secrets::{MemoryStore, TokenStore, ACCOUNT_KEY};
        use crate::test_support::{MockResponse, MockServer};
        use std::sync::Arc;
        use std::time::Duration;
        use tauri::async_runtime::block_on;

        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(
                200,
                r##"{"items":[{"id":"primary","summary":"Privat","backgroundColor":"#123456"},{"id":"team@group.calendar.google.com","summary":"Team","backgroundColor":"#abcdef"}]}"##,
            ),
            MockResponse::json(
                200,
                r#"{"items":[{"id":"e1","summary":"Teamrunde","start":{"dateTime":"2026-12-17T09:00:00Z"},"end":{"dateTime":"2026-12-17T10:00:00Z"},"description":"Agenda"}]}"#,
            ),
        ]);
        let dir = std::env::temp_dir().join(format!(
            "gotama-calendar-range-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let state = AppState::with_options(
            dir.clone(),
            store,
            format!("{}/tasks", server.base_url()),
            Duration::from_secs(5),
        )
        .with_google_bases(&server.base_url());
        ClientConfig {
            client_id: "1-test.apps.googleusercontent.com".to_string(),
            client_secret: None,
            project_id: None,
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_uri: format!("{}/token", server.base_url()),
        }
        .store(state.config_path())
        .unwrap();

        let items = block_on(range(
            &state,
            "2026-12-16T00:00:00.000Z",
            "2027-01-01T00:00:00.000Z",
            &["team@group.calendar.google.com".to_string()],
        ))
        .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].calendar_title, "Team");
        assert_eq!(items[0].description.as_deref(), Some("Agenda"));
        assert_eq!(items[0].color.as_deref(), Some("#abcdef"));
        let request = server.requests().last().cloned().unwrap();
        assert!(request.path.starts_with(
            "/calendar/calendars/team%40group.calendar.google.com/events?"
        ));

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn create_rejects_invalid_input_before_network() {
        use crate::secrets::MemoryStore;
        use std::sync::Arc;
        use std::time::Duration;
        use tauri::async_runtime::block_on;

        let dir = std::env::temp_dir().join(format!(
            "gotama-calendar-invalid-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState::with_options(
            dir.clone(),
            Arc::new(MemoryStore::available()),
            "http://127.0.0.1:1/tasks".to_string(),
            Duration::from_secs(1),
        );
        let base = NewCalendarEvent {
            title: "Termin".to_string(),
            start: "2026-12-18".to_string(),
            end: "2026-12-19".to_string(),
            all_day: true,
            location: None,
            description: None,
        };
        let empty_title = NewCalendarEvent {
            title: "   ".to_string(),
            ..base.clone()
        };
        assert!(block_on(create(&state, "primary", empty_title)).is_err());
        let bad_range = NewCalendarEvent {
            end: "2026-12-18".to_string(),
            ..base.clone()
        };
        assert!(block_on(create(&state, "primary", bad_range)).is_err());
        let bad_time = NewCalendarEvent {
            all_day: false,
            start: "2026-12-18T10:00:00Z".to_string(),
            end: "2026-12-18T09:00:00Z".to_string(),
            ..base.clone()
        };
        assert!(block_on(create(&state, "primary", bad_time)).is_err());
        assert!(block_on(create(&state, " ", base)).is_err());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn create_posts_event_and_returns_it() {
        use crate::oauth::client_config::ClientConfig;
        use crate::secrets::{MemoryStore, TokenStore, ACCOUNT_KEY};
        use crate::test_support::{MockResponse, MockServer};
        use std::sync::Arc;
        use std::time::Duration;
        use tauri::async_runtime::block_on;

        let server = MockServer::start(vec![
            MockResponse::json(200, r#"{"access_token":"a","expires_in":3599,"token_type":"Bearer"}"#),
            MockResponse::json(
                200,
                r#"{"id":"new-1","summary":"Urlaub","start":{"date":"2026-12-21"},"end":{"date":"2026-12-24"},"location":"Alpen"}"#,
            ),
        ]);
        let dir = std::env::temp_dir().join(format!(
            "gotama-calendar-create-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(MemoryStore::available());
        store.store(ACCOUNT_KEY, "refresh-1").unwrap();
        let state = AppState::with_options(
            dir.clone(),
            store,
            format!("{}/tasks", server.base_url()),
            Duration::from_secs(5),
        )
        .with_google_bases(&server.base_url());
        ClientConfig {
            client_id: "1-test.apps.googleusercontent.com".to_string(),
            client_secret: None,
            project_id: None,
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_uri: format!("{}/token", server.base_url()),
        }
        .store(state.config_path())
        .unwrap();

        let created = block_on(create(
            &state,
            "team@group.calendar.google.com",
            NewCalendarEvent {
                title: " Urlaub ".to_string(),
                start: "2026-12-21".to_string(),
                end: "2026-12-24".to_string(),
                all_day: true,
                location: Some("Alpen".to_string()),
                description: None,
            },
        ))
        .unwrap();

        assert_eq!(created.id, "new-1");
        assert_eq!(created.title, "Urlaub");
        assert!(created.all_day);
        assert_eq!(created.end.as_deref(), Some("2026-12-24"));
        let request = server.requests().last().cloned().unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.path,
            "/calendar/calendars/team%40group.calendar.google.com/events"
        );
        let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        assert_eq!(body["summary"], "Urlaub");
        assert_eq!(body["start"]["date"], "2026-12-21");
        assert_eq!(body["end"]["date"], "2026-12-24");
        assert_eq!(body["location"], "Alpen");
        assert!(body.get("description").is_none());

        std::fs::remove_dir_all(dir).ok();
    }
}
