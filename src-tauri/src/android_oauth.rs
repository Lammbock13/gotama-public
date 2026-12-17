//! Übergabe des OAuth-Rücksprungs von Android (MainActivity) an den
//! laufenden Browser-Flow. Der Rücksprung selbst wird in `callback.rs`
//! geprüft (Schema, Pfad, State, Code).

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use std::sync::Mutex;

static CALLBACK_URLS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock_callbacks() -> std::sync::MutexGuard<'static, Vec<String>> {
    CALLBACK_URLS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn clear_callbacks() {
    lock_callbacks().clear();
}

pub fn take_callback() -> Option<String> {
    let mut queue = lock_callbacks();
    if queue.is_empty() {
        None
    } else {
        Some(queue.remove(0))
    }
}

fn push_callback(url: String) {
    let mut queue = lock_callbacks();
    if queue.len() < 8 {
        queue.push(url);
    }
}

/// Wird von `MainActivity.onOAuthRedirect` aufgerufen, sobald der Browser
/// über das Custom Scheme in die App zurückleitet.
#[no_mangle]
pub extern "system" fn Java_app_personalgoogledashboard_desktop_MainActivity_onOAuthRedirect(
    mut env: JNIEnv,
    _class: JClass,
    url: JString,
) {
    if let Ok(value) = env.get_string(&url) {
        let value: String = value.into();
        if !value.is_empty() && value.len() <= 8192 {
            push_callback(value);
        }
    }
}
