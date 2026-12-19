mod cache;
mod commands;
mod downloads;
#[cfg(target_os = "android")]
mod android_keystore;
#[cfg(target_os = "android")]
mod android_oauth;
mod error;
mod google;
mod oauth;
mod preferences;
mod secrets;
mod session;
mod setup;
mod state;
mod update;

#[cfg(test)]
mod test_support;

#[cfg(test)]
mod wizard_selftest;

use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(not(target_os = "android"))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    builder
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config_dir)?;

            let preferences = preferences::PreferencesStore::new(config_dir.clone());
            let state = state::AppState::new(
                config_dir.clone(),
                Arc::new(secrets::KeyringStore::with_dir(config_dir)),
            );
            app.manage(state);
            app.manage(preferences);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::secure_storage_status,
            commands::open_external_link,
            commands::oauth_connect,
            commands::oauth_add_profile,
            commands::oauth_cancel,
            commands::setup_status,
            commands::setup_complete,
            commands::setup_dismiss,
            commands::setup_reset,
            commands::connection_status,
            commands::connection_verify,
            commands::services_check,
            commands::connection_disconnect,
            commands::profiles_list,
            commands::profile_switch,
            commands::preferences_get,
            commands::preferences_set_scale,
            commands::preferences_set_language,
            commands::preferences_set_appearance,
            commands::preferences_set_accent,
            commands::gmail_messages,
            commands::gmail_prefetch,
            commands::gmail_list,
            commands::gmail_get,
            commands::gmail_modify,
            commands::gmail_trash,
            commands::gmail_untrash,
            commands::gmail_batch_modify,
            commands::gmail_batch_trash,
            commands::gmail_batch_untrash,
            commands::gmail_send,
            commands::gmail_attachment,
            commands::calendar_events,
            commands::calendar_list,
            commands::calendar_range,
            commands::calendar_create,
            commands::drive_files,
            commands::drive_list,
            commands::drive_preview,
            commands::drive_download,
            commands::download_save,
            commands::docs_list,
            commands::docs_get,
            commands::docs_update,
            commands::docs_create,
            commands::tasks_lists,
            commands::tasks_list,
            commands::task_create,
            commands::task_update,
            commands::task_set_completed,
            commands::task_delete,
            commands::update_check,
            commands::update_install,
            commands::update_open_download
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Start der Anwendung");
}
