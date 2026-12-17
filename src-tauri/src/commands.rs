use crate::error::{AppResult, ErrorDto};
use crate::google::calendar::{CalendarEventItem, CalendarInfo};
use crate::google::check::ServiceCheck;
use crate::google::docs::DocsDocument;
use crate::google::drive::{DriveDownload, DriveFile, DriveListResult, DrivePreview};
use crate::google::gmail::{
    GmailAttachmentData, GmailDetail, GmailListResult, GmailSendResult, MailMessage,
};
use crate::downloads::SavedDownload;
use crate::google::tasks::{Task, TaskList};
use crate::oauth::flow::BrowserOpener;
use crate::preferences::{PreferencesStore, UiPreferences};
use crate::secrets::{self, SecureStorageStatus};
use crate::setup::SetupStatus;
use crate::state::{
    AppState, ConnectionStatus, DisconnectOutcome, ProfileSummary, VerifyResult,
};
use serde::Serialize;
use tauri::State;
#[cfg(target_os = "android")]
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
pub struct AppInfo {
    name: String,
    version: String,
    platform: String,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    let package = app.package_info();

    AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        platform: std::env::consts::OS.to_string(),
    }
}

/// Prüft nur, ob der Systemschlüsselspeicher erreichbar ist. Es wird nichts
/// geschrieben und kein Token gelesen.
#[tauri::command]
pub fn secure_storage_status() -> SecureStorageStatus {
    secrets::status()
}

/// Öffnet die Anmeldung ausschließlich im Systembrowser. Google blockiert
/// eingebettete Benutzeragenten.
struct SystemBrowser {
    #[cfg(target_os = "android")]
    app: tauri::AppHandle,
}

impl SystemBrowser {
    fn new(app: tauri::AppHandle) -> Self {
        #[cfg(target_os = "android")]
        {
            Self { app }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = app;
            Self {}
        }
    }
}

impl BrowserOpener for SystemBrowser {
    fn open(&self, url: &str) -> AppResult<()> {
        // Android: Die freie Funktion `tauri_plugin_opener::open_url` startet
        // nur Desktop-Programme (xdg-open und ähnliche) und öffnet deshalb
        // keinen Browser. Der Plugin-Handle spricht die native
        // OpenerPlugin-Klasse an. Zuerst ein Custom Tab; wenn das nicht geht,
        // öffnet das Plugin den Standardbrowser per ACTION_VIEW mit
        // FLAG_ACTIVITY_NEW_TASK. Desktop bleibt unverändert.
        #[cfg(target_os = "android")]
        {
            if self
                .app
                .opener()
                .open_url(url, Some("inAppBrowser"))
                .is_ok()
            {
                return Ok(());
            }

            return self
                .app
                .opener()
                .open_url(url, None::<&str>)
                .map_err(|_| ErrorDto::new("browser_open_failed"));
        }

        #[cfg(not(target_os = "android"))]
        {
            tauri_plugin_opener::open_url(url, None::<&str>)
                .map_err(|_| ErrorDto::new("browser_open_failed"))
        }
    }
}

/// Öffnet einen fest erlaubten externen Link im Systembrowser. Die Adresse
/// kommt nicht aus der Oberfläche; so lassen sich nur bekannte Ziele öffnen.
#[tauri::command]
pub fn open_external_link(app: tauri::AppHandle, target: String) -> Result<(), ErrorDto> {
    let url = match target.as_str() {
        "mcww" => "https://mcww.devs.surf/",
        "email" => "mailto:mcww13@gmail.com",
        "phone" => "tel:+491637298401",
        _ => return Err(ErrorDto::new("internal")),
    };
    SystemBrowser::new(app).open(url)
}

#[tauri::command]
pub async fn oauth_connect(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ConnectionStatus, ErrorDto> {
    let browser = SystemBrowser::new(app);
    state.connect(&browser).await
}

/// Verbindet ein weiteres Google-Konto als eigenes Profil und aktiviert es.
#[tauri::command]
pub async fn oauth_add_profile(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ConnectionStatus, ErrorDto> {
    let browser = SystemBrowser::new(app);
    state.add_profile(&browser).await
}

/// Beendet das Warten auf die Browser-Bestätigung. Der lokale Callback-Port
/// wird geschlossen; der laufende Aufruf endet mit `cancelled`.
#[tauri::command]
pub fn oauth_cancel(state: State<'_, AppState>) {
    state.cancel_connect();
}

#[tauri::command]
pub fn setup_status(state: State<'_, AppState>) -> SetupStatus {
    state.setup_status()
}

#[tauri::command]
pub fn setup_complete(state: State<'_, AppState>) -> Result<SetupStatus, ErrorDto> {
    state.complete_setup()
}

#[tauri::command]
pub fn setup_dismiss(state: State<'_, AppState>) -> Result<SetupStatus, ErrorDto> {
    state.dismiss_setup()
}

#[tauri::command]
pub fn setup_reset(state: State<'_, AppState>) -> Result<SetupStatus, ErrorDto> {
    state.reset_setup()
}

#[tauri::command]
pub fn connection_status(state: State<'_, AppState>) -> ConnectionStatus {
    state.status()
}

#[tauri::command]
pub async fn connection_verify(state: State<'_, AppState>) -> Result<VerifyResult, ErrorDto> {
    state.verify().await
}

/// Prüft alle Dienste mit echten Testaufrufen.
#[tauri::command]
pub async fn services_check(state: State<'_, AppState>) -> Result<Vec<ServiceCheck>, ErrorDto> {
    state.check_services().await
}

#[tauri::command]
pub async fn gmail_messages(state: State<'_, AppState>) -> Result<Vec<MailMessage>, ErrorDto> {
    crate::google::gmail::messages(&*state).await
}

#[tauri::command]
pub async fn gmail_list(
    state: State<'_, AppState>,
    folder: Option<String>,
    unread_only: Option<bool>,
    query: Option<String>,
    page_token: Option<String>,
) -> Result<GmailListResult, ErrorDto> {
    crate::google::gmail::list(
        &*state,
        folder.as_deref(),
        unread_only.unwrap_or(false),
        query.as_deref(),
        page_token.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn gmail_get(
    state: State<'_, AppState>,
    message_id: String,
) -> Result<GmailDetail, ErrorDto> {
    crate::google::gmail::get(&*state, &message_id).await
}

#[tauri::command]
pub async fn gmail_modify(
    state: State<'_, AppState>,
    message_id: String,
    add_labels: Option<Vec<String>>,
    remove_labels: Option<Vec<String>>,
) -> Result<(), ErrorDto> {
    crate::google::gmail::modify(
        &*state,
        &message_id,
        &add_labels.unwrap_or_default(),
        &remove_labels.unwrap_or_default(),
    )
    .await
}

#[tauri::command]
pub async fn gmail_trash(state: State<'_, AppState>, message_id: String) -> Result<(), ErrorDto> {
    crate::google::gmail::trash(&*state, &message_id).await
}

#[tauri::command]
pub async fn gmail_untrash(state: State<'_, AppState>, message_id: String) -> Result<(), ErrorDto> {
    crate::google::gmail::untrash(&*state, &message_id).await
}

#[tauri::command]
pub async fn gmail_send(
    state: State<'_, AppState>,
    to: String,
    cc: Option<String>,
    subject: String,
    body: String,
    thread_id: Option<String>,
    in_reply_to: Option<String>,
    references: Option<String>,
) -> Result<GmailSendResult, ErrorDto> {
    crate::google::gmail::send(
        &*state,
        &to,
        cc.as_deref(),
        &subject,
        &body,
        thread_id.as_deref(),
        in_reply_to.as_deref(),
        references.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn gmail_attachment(
    state: State<'_, AppState>,
    message_id: String,
    attachment_id: String,
) -> Result<GmailAttachmentData, ErrorDto> {
    crate::google::gmail::attachment(&*state, &message_id, &attachment_id).await
}

#[tauri::command]
pub async fn calendar_events(
    state: State<'_, AppState>,
) -> Result<Vec<CalendarEventItem>, ErrorDto> {
    crate::google::calendar::events(&*state).await
}

#[tauri::command]
pub async fn calendar_list(
    state: State<'_, AppState>,
) -> Result<Vec<CalendarInfo>, ErrorDto> {
    crate::google::calendar::calendars(&*state).await
}

#[tauri::command]
pub async fn calendar_range(
    state: State<'_, AppState>,
    time_min: String,
    time_max: String,
    calendar_ids: Vec<String>,
) -> Result<Vec<CalendarEventItem>, ErrorDto> {
    crate::google::calendar::range(&*state, &time_min, &time_max, &calendar_ids).await
}

#[tauri::command]
pub async fn drive_files(state: State<'_, AppState>) -> Result<Vec<DriveFile>, ErrorDto> {
    crate::google::drive::files(&*state).await
}

#[tauri::command]
pub async fn drive_list(
    state: State<'_, AppState>,
    folder_id: Option<String>,
    query: Option<String>,
    page_token: Option<String>,
) -> Result<DriveListResult, ErrorDto> {
    crate::google::drive::list(
        &*state,
        folder_id.as_deref(),
        query.as_deref(),
        page_token.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn drive_preview(
    state: State<'_, AppState>,
    file_id: String,
) -> Result<DrivePreview, ErrorDto> {
    crate::google::drive::preview(&*state, &file_id).await
}

#[tauri::command]
pub async fn drive_download(
    state: State<'_, AppState>,
    file_id: String,
) -> Result<DriveDownload, ErrorDto> {
    crate::google::drive::download(&*state, &file_id).await
}

/// Speichert eine heruntergeladene Datei auf Android in „Downloads“.
#[tauri::command]
pub fn download_save(
    filename: String,
    mime_type: String,
    data_base64: String,
) -> Result<SavedDownload, ErrorDto> {
    crate::downloads::save(&filename, &mime_type, &data_base64)
}

#[tauri::command]
pub async fn docs_list(state: State<'_, AppState>) -> Result<Vec<DriveFile>, ErrorDto> {
    crate::google::docs::list(&*state).await
}

#[tauri::command]
pub async fn docs_get(
    state: State<'_, AppState>,
    document_id: String,
) -> Result<DocsDocument, ErrorDto> {
    crate::google::docs::get(&*state, &document_id).await
}

#[tauri::command]
pub async fn docs_update(
    state: State<'_, AppState>,
    document_id: String,
    text: String,
) -> Result<DocsDocument, ErrorDto> {
    crate::google::docs::update(&*state, &document_id, &text).await
}

#[tauri::command]
pub async fn docs_create(
    state: State<'_, AppState>,
    title: String,
) -> Result<DocsDocument, ErrorDto> {
    crate::google::docs::create(&*state, &title).await
}

#[tauri::command]
pub async fn connection_disconnect(
    state: State<'_, AppState>,
) -> Result<DisconnectOutcome, ErrorDto> {
    state.disconnect().await
}

#[tauri::command]
pub fn profiles_list(state: State<'_, AppState>) -> Vec<ProfileSummary> {
    state.profiles()
}

#[tauri::command]
pub fn profile_switch(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<ConnectionStatus, ErrorDto> {
    state.switch_profile(&profile_id)
}

#[tauri::command]
pub fn preferences_get(preferences: State<'_, PreferencesStore>) -> UiPreferences {
    preferences.load()
}

#[tauri::command]
pub fn preferences_set_scale(
    preferences: State<'_, PreferencesStore>,
    scale: String,
) -> Result<UiPreferences, ErrorDto> {
    preferences.set_scale(&scale)
}

#[tauri::command]
pub fn preferences_set_language(
    preferences: State<'_, PreferencesStore>,
    language: String,
) -> Result<UiPreferences, ErrorDto> {
    preferences.set_language(&language)
}

#[tauri::command]
pub fn preferences_set_appearance(
    preferences: State<'_, PreferencesStore>,
    appearance: String,
) -> Result<UiPreferences, ErrorDto> {
    preferences.set_appearance(&appearance)
}

#[tauri::command]
pub fn preferences_set_accent(
    preferences: State<'_, PreferencesStore>,
    accent: String,
) -> Result<UiPreferences, ErrorDto> {
    preferences.set_accent(&accent)
}

#[tauri::command]
pub async fn tasks_lists(state: State<'_, AppState>) -> Result<Vec<TaskList>, ErrorDto> {
    state.tasks().lists(&*state).await
}

#[tauri::command]
pub async fn tasks_list(
    state: State<'_, AppState>,
    list_id: String,
    show_completed: bool,
) -> Result<Vec<Task>, ErrorDto> {
    state
        .tasks()
        .tasks(&*state, &list_id, show_completed)
        .await
}

#[tauri::command]
pub async fn task_create(
    state: State<'_, AppState>,
    list_id: String,
    title: String,
    notes: Option<String>,
    due: Option<String>,
) -> Result<Task, ErrorDto> {
    state
        .tasks()
        .create(
            &*state,
            &list_id,
            &title,
            notes.as_deref(),
            due.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn task_update(
    state: State<'_, AppState>,
    list_id: String,
    task_id: String,
    title: Option<String>,
    notes: Option<String>,
    due: Option<String>,
) -> Result<Task, ErrorDto> {
    state
        .tasks()
        .update(
            &*state,
            &list_id,
            &task_id,
            title.as_deref(),
            notes.as_deref(),
            due.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn task_set_completed(
    state: State<'_, AppState>,
    list_id: String,
    task_id: String,
    completed: bool,
) -> Result<Task, ErrorDto> {
    state
        .tasks()
        .set_completed(&*state, &list_id, &task_id, completed)
        .await
}

#[tauri::command]
pub async fn task_delete(
    state: State<'_, AppState>,
    list_id: String,
    task_id: String,
) -> Result<(), ErrorDto> {
    state.tasks().delete(&*state, &list_id, &task_id).await
}
