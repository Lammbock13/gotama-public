//! Speichert heruntergeladene Dateien auf dem Gerät.
//!
//! Auf Desktop speichert die Oberfläche selbst über den Standard-Download.
//! Android braucht den nativen Weg: In einer WebView funktioniert der
//! Blob-Download nicht. `MainActivity.saveDownload` schreibt die Datei ab
//! Android 10 über MediaStore in „Downloads“, davor in den app-eigenen
//! Download-Ordner.

use crate::error::{AppResult, ErrorDto};
use base64::Engine;
use serde::Serialize;

const MAX_SAVE_BYTES: usize = 16 * 1024 * 1024;
const MAX_BASE64_LEN: usize = 24 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDownload {
    pub filename: String,
    pub location: String,
}

pub fn save(
    filename: &str,
    mime_type: &str,
    data_base64: &str,
) -> AppResult<SavedDownload> {
    let filename = filename.trim();
    if filename.is_empty() || filename.len() > 200 {
        return Err(ErrorDto::new("download_failed"));
    }
    if data_base64.len() > MAX_BASE64_LEN {
        return Err(ErrorDto::new("file_too_large"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64)
        .map_err(|_| ErrorDto::new("download_failed"))?;
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(ErrorDto::new("file_too_large"));
    }

    #[cfg(target_os = "android")]
    {
        let mime_type = if mime_type.trim().is_empty() {
            "application/octet-stream"
        } else {
            mime_type.trim()
        };
        let location = save_android(filename, mime_type, &bytes)?;
        Ok(SavedDownload {
            filename: filename.to_string(),
            location,
        })
    }

    #[cfg(not(target_os = "android"))]
    {
        let _ = (mime_type, bytes);
        Err(ErrorDto::new("download_failed"))
    }
}

#[cfg(target_os = "android")]
fn save_android(filename: &str, mime_type: &str, bytes: &[u8]) -> AppResult<String> {
    use jni::objects::{JObject, JString, JValue};
    use jni::JavaVM;

    let context = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }
        .map_err(|_| ErrorDto::new("download_failed"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|_| ErrorDto::new("download_failed"))?;
    let activity = unsafe { JObject::from_raw(context.context().cast()) };

    let outcome: jni::errors::Result<String> = env.with_local_frame(16, |env| {
        let name = env.new_string(filename)?;
        let mime = env.new_string(mime_type)?;
        let data = env.byte_array_from_slice(bytes)?;
        let value = env.call_method(
            &activity,
            "saveDownload",
            "(Ljava/lang/String;Ljava/lang/String;[B)Ljava/lang/String;",
            &[
                JValue::from(&name),
                JValue::from(&mime),
                JValue::from(&data),
            ],
        )?;
        let location: String = env.get_string(&JString::from(value.l()?))?.into();
        Ok(location)
    });

    match outcome {
        Ok(location) if !location.is_empty() => Ok(location),
        Ok(_) => Err(ErrorDto::new("download_failed")),
        Err(_) => {
            let _ = env.exception_clear();
            Err(ErrorDto::new("download_failed"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_names_and_invalid_base64() {
        assert!(save("", "text/plain", "aGVsbG8=").unwrap_err().is("download_failed"));
        assert!(save("a.txt", "text/plain", "not base64").unwrap_err().is("download_failed"));
    }

    #[test]
    fn rejects_oversized_payloads() {
        let huge = "A".repeat(MAX_BASE64_LEN + 1);
        assert!(save("a.txt", "text/plain", &huge).unwrap_err().is("file_too_large"));
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn desktop_reports_download_failed() {
        assert!(save("a.txt", "text/plain", "aGVsbG8=").unwrap_err().is("download_failed"));
    }
}
