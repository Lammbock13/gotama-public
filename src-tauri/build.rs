use std::path::{Path, PathBuf};

/// Baut den Google-Zugang ins Programm ein.
///
/// Die Werte kommen aus der Umgebung (`GOTAMA_CLIENT_ID`,
/// `GOTAMA_CLIENT_SECRET`) oder aus einer Datei außerhalb des Repositorys:
/// `$GOTAMA_PRODUCT_CLIENT_FILE`, sonst
/// `$XDG_CONFIG_HOME/gotama/product-client.json` (Vorgabe `~/.config`).
///
/// Nur der Release-Build bekommt die Werte. Ein Debug-Build (Tests,
/// Entwicklung) bleibt leer, damit kein Geheimwert in Testartefakten landet.
fn main() {
    emit_product_client();
    tauri_build::build()
}

fn emit_product_client() {
    println!("cargo:rerun-if-env-changed=GOTAMA_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=GOTAMA_CLIENT_SECRET");
    println!("cargo:rerun-if-env-changed=GOTAMA_PRODUCT_CLIENT_FILE");

    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    let client = if release { load_client() } else { None };

    if release && client.is_none() {
        println!(
            "cargo:warning=Kein Google-Zugang eingebaut. GOTAMA_CLIENT_ID setzen oder ~/.config/gotama/product-client.json anlegen."
        );
    }

    let (id, secret) = match &client {
        Some((id, secret)) => (format!("Some({id:?})"), format!("Some({secret:?})")),
        None => ("None".to_string(), "None".to_string()),
    };

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR fehlt");
    let target = PathBuf::from(out_dir).join("product_client.rs");
    let source = format!(
        "// Erzeugt vom Build-Skript aus einer Datei außerhalb des Repositorys.\n\
         pub const PRODUCT_CLIENT_ID: Option<&str> = {id};\n\
         pub const PRODUCT_CLIENT_SECRET: Option<&str> = {secret};\n"
    );

    std::fs::write(&target, source).expect("product_client.rs ist nicht schreibbar");
}

fn load_client() -> Option<(String, String)> {
    let secret = std::env::var("GOTAMA_CLIENT_SECRET")
        .ok()
        .map(|value| value.trim().to_string())
        .unwrap_or_default();

    let from_env = std::env::var("GOTAMA_CLIENT_ID")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    if let Some(id) = from_env {
        return Some((id, secret));
    }

    read_client_file(&product_file()?)
}

fn product_file() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("GOTAMA_PRODUCT_CLIENT_FILE") {
        return Some(PathBuf::from(path));
    }

    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;

    Some(base.join("gotama").join("product-client.json"))
}

fn read_client_file(path: &Path) -> Option<(String, String)> {
    println!("cargo:rerun-if-changed={}", path.display());

    let raw = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let root = value.get("installed").unwrap_or(&value);

    let id = first_string(root, &["client_id", "clientId"])?;
    let secret = first_string(root, &["client_secret", "clientSecret"]).unwrap_or_default();

    Some((id, secret))
}

fn first_string(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(|entry| entry.as_str())
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    })
}
