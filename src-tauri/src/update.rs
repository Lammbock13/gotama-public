//! Update-Prüfung und Update-Einspielung.
//!
//! Die App ruft ausschließlich den festen Update-Kanal per HTTPS-GET ab. Es
//! werden keine Kennungen, Kontodaten oder Installations-IDs gesendet. Das
//! Manifest `latest.json` wird mit einer eingebauten minisign-Signatur
//! geprüft; erst danach werden Version, Plattform und Prüfsummen ausgewertet.
//! Schlägt Signatur oder SHA-256 fehl, wird nichts installiert.

use crate::error::ErrorDto;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Duration;

/// Fester Update-Kanal. Getrennt von der Landing-Page.
pub const UPDATE_BASE_URL: &str = "https://gotama-updates.pages.dev";
pub const UPDATE_MANIFEST_URL: &str = "https://gotama-updates.pages.dev/stable/latest.json";
pub const UPDATE_MANIFEST_SIGNATURE_URL: &str =
    "https://gotama-updates.pages.dev/stable/latest.json.sig";
pub const UPDATE_FILES_BASE: &str = "https://gotama-updates.pages.dev/files/";

/// Öffentlicher minisign-Schlüssel (Tauri-Format, Inhalt der `.pub`-Datei als
/// Base64). Der private Schlüssel liegt außerhalb des Repos.
pub const UPDATE_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEYyQUUwNjhDRDUzMjIyNjYKUldSbUlqTFZqQWF1OGhwUWpMZE9NMFNGaytiejdMOW5VZEFGa0h5RThLRDdRUnJIdWtnM1Bud2cK";

const MANIFEST_TIMEOUT_SECS: u64 = 10;
const DOWNLOAD_TIMEOUT_SECS: u64 = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Network,
    InvalidManifest,
    InvalidSignature,
    InvalidChecksum,
    InvalidUrl,
    UnsupportedPlatform,
    ManualOnly,
    InstallFailed,
}

impl UpdateError {
    pub fn code(&self) -> &'static str {
        match self {
            UpdateError::Network => "update_network",
            UpdateError::InvalidManifest => "update_invalid_manifest",
            UpdateError::InvalidSignature => "update_invalid_signature",
            UpdateError::InvalidChecksum => "update_invalid_checksum",
            UpdateError::InvalidUrl => "update_invalid_url",
            UpdateError::UnsupportedPlatform => "update_unsupported_platform",
            UpdateError::ManualOnly => "update_manual_only",
            UpdateError::InstallFailed => "update_install_failed",
        }
    }
}

impl From<UpdateError> for ErrorDto {
    fn from(error: UpdateError) -> Self {
        ErrorDto::new(error.code())
    }
}

/// Ein Eintrag je Plattform im Manifest.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct PlatformEntry {
    pub url: String,
    #[serde(default)]
    pub signature: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default, rename = "versionCode", alias = "version_code")]
    pub version_code: Option<u64>,
}

/// Manifest `latest.json`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub pub_date: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub platforms: HashMap<String, PlatformEntry>,
}

/// Ergebnis einer Update-Prüfung für die Oberfläche.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub available: bool,
    pub current_version: String,
    pub platform: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    /// `auto` (Windows), `browser` (macOS, Android), `apt` (Linux), `none`.
    pub action: String,
    pub manual_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Option<String>,
}

impl Version {
    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        let (core, prerelease) = match trimmed.split_once('-') {
            Some((core, pre)) => {
                if pre.is_empty() {
                    return None;
                }
                (core, Some(pre.to_string()))
            }
            None => (trimmed, None),
        };
        // Build-Metadaten haben für den Vergleich keine Bedeutung.
        let core = core.split('+').next().unwrap_or(core);
        let mut parts = core.split('.');
        let major = parse_number(parts.next()?)?;
        let minor = parse_number(parts.next()?)?;
        let patch = parse_number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            prerelease,
        })
    }
}

fn parse_number(value: &str) -> Option<u64> {
    if value.is_empty() || !value.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => compare_prerelease(left, right),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(left: &str, right: &str) -> Ordering {
    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => {
                let a_num = parse_number(a);
                let b_num = parse_number(b);
                let ordering = match (a_num, b_num) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => a.cmp(b),
                };
                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
        }
    }
}

/// Vergleicht zwei Versionszeichenketten. `None`, wenn eine ungültig ist.
pub fn compare_versions(remote: &str, current: &str) -> Option<Ordering> {
    Some(Version::parse(remote)?.cmp(&Version::parse(current)?))
}

/// Plattform-Kennung im Manifest, passend zum laufenden Gerät.
pub fn current_platform() -> Option<&'static str> {
    #[cfg(target_os = "windows")]
    {
        Some("windows-x86_64")
    }
    #[cfg(target_os = "macos")]
    {
        if cfg!(target_arch = "aarch64") {
            Some("darwin-aarch64")
        } else {
            Some("darwin-x86_64")
        }
    }
    #[cfg(target_os = "linux")]
    {
        Some("linux-x86_64")
    }
    #[cfg(target_os = "android")]
    {
        Some("android-aarch64")
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    )))]
    {
        None
    }
}

fn action_for(platform: &str) -> &'static str {
    match platform {
        "windows-x86_64" => "auto",
        "darwin-x86_64" | "darwin-aarch64" | "android-aarch64" => "browser",
        "linux-x86_64" => "apt",
        _ => "none",
    }
}

/// Dekodiert den eingebauten öffentlichen Schlüssel im Tauri-Format
/// (Base64 des Minisign-Pub-Dateiinhalts).
pub fn decode_public_key(pubkey_b64: &str) -> Result<PublicKey, UpdateError> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(pubkey_b64.trim())
        .map_err(|_| UpdateError::InvalidSignature)?;
    let text = String::from_utf8(decoded).map_err(|_| UpdateError::InvalidSignature)?;
    PublicKey::decode(&text).map_err(|_| UpdateError::InvalidSignature)
}

/// Dekodiert eine minisign-Signatur im Tauri-Format (Base64 des
/// Signaturdateiinhalts).
pub fn decode_signature(signature_b64: &str) -> Result<Signature, UpdateError> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(signature_b64.trim())
        .map_err(|_| UpdateError::InvalidSignature)?;
    let text = String::from_utf8(decoded).map_err(|_| UpdateError::InvalidSignature)?;
    Signature::decode(&text).map_err(|_| UpdateError::InvalidSignature)
}

/// Prüft eine minisign-Signatur gegen Daten und öffentlichen Schlüssel.
pub fn verify_minisign(
    data: &[u8],
    signature_b64: &str,
    pubkey_b64: &str,
) -> Result<(), UpdateError> {
    let public_key = decode_public_key(pubkey_b64)?;
    let signature = decode_signature(signature_b64)?;
    public_key
        .verify(data, &signature, true)
        .map_err(|_| UpdateError::InvalidSignature)
}

#[allow(dead_code)]
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|ch| ch.is_ascii_hexdigit())
}

pub fn http_client(timeout_secs: u64) -> Result<reqwest::Client, UpdateError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|_| UpdateError::Network)
}

/// Lädt Manifest und Signatur per einfachem GET. Keine Kennungen, keine
/// benutzerdefinierten Kopfzeilen.
pub async fn fetch_manifest_pair(
    client: &reqwest::Client,
    manifest_url: &str,
    signature_url: &str,
) -> Result<(Vec<u8>, String), UpdateError> {
    let manifest_response = client
        .get(manifest_url)
        .send()
        .await
        .map_err(|_| UpdateError::Network)?;
    if !manifest_response.status().is_success() {
        return Err(UpdateError::Network);
    }
    let manifest_bytes = manifest_response
        .bytes()
        .await
        .map_err(|_| UpdateError::Network)?
        .to_vec();

    let signature_response = client
        .get(signature_url)
        .send()
        .await
        .map_err(|_| UpdateError::Network)?;
    if !signature_response.status().is_success() {
        return Err(UpdateError::Network);
    }
    let signature = signature_response
        .text()
        .await
        .map_err(|_| UpdateError::Network)?;
    Ok((manifest_bytes, signature.trim().to_string()))
}

/// Prüft die Signatur des Manifests und liest es aus. Unsigniert oder mit
/// falscher Signatur wird das Manifest abgelehnt.
pub fn parse_and_verify_manifest(
    manifest_bytes: &[u8],
    signature_b64: &str,
    pubkey_b64: &str,
) -> Result<Manifest, UpdateError> {
    verify_minisign(manifest_bytes, signature_b64, pubkey_b64)?;

    let manifest: Manifest =
        serde_json::from_slice(manifest_bytes).map_err(|_| UpdateError::InvalidManifest)?;
    if Version::parse(&manifest.version).is_none() {
        return Err(UpdateError::InvalidManifest);
    }

    for entry in manifest.platforms.values() {
        if entry.url.is_empty() {
            return Err(UpdateError::InvalidManifest);
        }
        let sha = entry.sha256.as_deref().ok_or(UpdateError::InvalidManifest)?;
        if !valid_sha256(sha) {
            return Err(UpdateError::InvalidManifest);
        }
    }

    Ok(manifest)
}

/// Wertet ein bereits signaturgeprüftes Manifest aus. Die Download-Adresse
/// muss unter dem Update-Kanal liegen; fremde Hosts werden abgelehnt.
pub fn evaluate(
    manifest: &Manifest,
    current_version: &str,
    platform: &str,
    files_base: &str,
) -> Result<UpdateStatus, UpdateError> {
    let current = Version::parse(current_version).ok_or(UpdateError::InvalidManifest)?;
    let remote = Version::parse(&manifest.version).ok_or(UpdateError::InvalidManifest)?;

    let action = action_for(platform);
    if action == "none" {
        return Err(UpdateError::UnsupportedPlatform);
    }

    let entry = match manifest.platforms.get(platform) {
        Some(entry) => entry,
        None => {
            return Ok(UpdateStatus {
                available: false,
                current_version: current_version.to_string(),
                platform: platform.to_string(),
                version: None,
                notes: None,
                pub_date: None,
                action: action.to_string(),
                manual_url: None,
            })
        }
    };

    if !entry.url.starts_with(files_base) {
        return Err(UpdateError::InvalidUrl);
    }
    let sha = entry.sha256.as_deref().ok_or(UpdateError::InvalidManifest)?;
    if !valid_sha256(sha) {
        return Err(UpdateError::InvalidManifest);
    }

    if remote <= current {
        return Ok(UpdateStatus {
            available: false,
            current_version: current_version.to_string(),
            platform: platform.to_string(),
            version: None,
            notes: None,
            pub_date: None,
            action: action.to_string(),
            manual_url: None,
        });
    }

    let manual_url = if action == "browser" {
        Some(entry.url.clone())
    } else {
        None
    };

    Ok(UpdateStatus {
        available: true,
        current_version: current_version.to_string(),
        platform: platform.to_string(),
        version: Some(manifest.version.clone()),
        notes: manifest.notes.clone(),
        pub_date: manifest.pub_date.clone(),
        action: action.to_string(),
        manual_url,
    })
}

/// Kompletter Prüflauf: Manifest + Signatur laden, Signatur prüfen, Version
/// vergleichen. Ein Fehler wird nach oben gegeben; der Aufrufer schweigt dann.
pub async fn check_update(
    client: &reqwest::Client,
    manifest_url: &str,
    signature_url: &str,
    pubkey_b64: &str,
    current_version: &str,
    platform: &str,
    files_base: &str,
) -> Result<UpdateStatus, UpdateError> {
    let (manifest_bytes, signature) =
        fetch_manifest_pair(client, manifest_url, signature_url).await?;
    let manifest = parse_and_verify_manifest(&manifest_bytes, &signature, pubkey_b64)?;
    evaluate(&manifest, current_version, platform, files_base)
}

/// Lädt eine Datei aus dem Update-Kanal, prüft zuerst die SHA-256 und danach
/// die minisign-Signatur (falls im Manifest vorhanden). Bei Abweichung wird
/// nichts zurückgegeben.
#[allow(dead_code)]
pub async fn download_artifact(
    client: &reqwest::Client,
    url: &str,
    expected_sha256: &str,
    signature_b64: Option<&str>,
    pubkey_b64: &str,
    files_base: &str,
) -> Result<Vec<u8>, UpdateError> {
    if !url.starts_with(files_base) || !valid_sha256(expected_sha256) {
        return Err(UpdateError::InvalidUrl);
    }

    let response = client.get(url).send().await.map_err(|_| UpdateError::Network)?;
    if !response.status().is_success() {
        return Err(UpdateError::Network);
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| UpdateError::Network)?
        .to_vec();

    if !sha256_hex(&bytes).eq_ignore_ascii_case(expected_sha256) {
        return Err(UpdateError::InvalidChecksum);
    }

    if let Some(signature) = signature_b64 {
        verify_minisign(&bytes, signature, pubkey_b64)?;
    }

    Ok(bytes)
}

/// Lädt, prüft und installiert das Update auf Windows über den Tauri-Updater.
/// Die heruntergeladene Datei wird vor der Installation nochmals gegen die
/// Signatur des Manifests geprüft. Bei jedem Fehler bleibt die alte Version.
#[cfg(target_os = "windows")]
pub async fn install_windows(app: &tauri::AppHandle) -> Result<(), UpdateError> {
    use tauri_plugin_updater::UpdaterExt;

    let current_version = app.package_info().version.to_string();
    let platform = current_platform().ok_or(UpdateError::UnsupportedPlatform)?;
    let client = http_client(MANIFEST_TIMEOUT_SECS)?;

    let (manifest_bytes, manifest_signature) = fetch_manifest_pair(
        &client,
        UPDATE_MANIFEST_URL,
        UPDATE_MANIFEST_SIGNATURE_URL,
    )
    .await?;
    let manifest = parse_and_verify_manifest(
        &manifest_bytes,
        &manifest_signature,
        UPDATE_PUBLIC_KEY,
    )?;
    let status = evaluate(
        &manifest,
        &current_version,
        platform,
        UPDATE_FILES_BASE,
    )?;
    if !status.available {
        return Err(UpdateError::InvalidManifest);
    }

    let entry = manifest
        .platforms
        .get(platform)
        .ok_or(UpdateError::InvalidManifest)?;
    let sha256 = entry.sha256.as_deref().ok_or(UpdateError::InvalidManifest)?;

    let download_client = http_client(DOWNLOAD_TIMEOUT_SECS)?;
    let bytes = download_artifact(
        &download_client,
        &entry.url,
        sha256,
        entry.signature.as_deref(),
        UPDATE_PUBLIC_KEY,
        UPDATE_FILES_BASE,
    )
    .await?;

    let endpoint = reqwest::Url::parse(UPDATE_MANIFEST_URL).map_err(|_| UpdateError::InvalidUrl)?;
    let updater = app
        .updater_builder()
        .pubkey(UPDATE_PUBLIC_KEY.to_string())
        .endpoints(vec![endpoint])
        .map_err(|_| UpdateError::InvalidManifest)?
        .build()
        .map_err(|_| UpdateError::InvalidManifest)?;

    let update = updater
        .check()
        .await
        .map_err(|_| UpdateError::InvalidManifest)?
        .ok_or(UpdateError::InvalidManifest)?;

    // Nur das zuvor signaturgeprüfte Manifest und die geprüfte Datei zulassen.
    if update.version != manifest.version || update.download_url.as_str() != entry.url {
        return Err(UpdateError::InvalidManifest);
    }

    update
        .verify(&bytes)
        .map_err(|_| UpdateError::InstallFailed)?;
    update
        .install(&bytes)
        .map_err(|_| UpdateError::InstallFailed)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockResponse, MockServer};
    use tauri::async_runtime::block_on;

    // Mit dem Testschlüssel signierte Beispiele (der private Schlüssel liegt
    // nicht im Repository). Inhalt von `gs-test.txt`: "hi gotama".
    const TEST_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEYyQUUwNjhDRDUzMjIyNjYKUldSbUlqTFZqQWF1OGhwUWpMZE9NMFNGaytiejdMOW5VZEFGa0h5RThLRDdRUnJIdWtnM1Bud2cK";
    const TEST_ARTIFACT_SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSbUlqTFZqQWF1OHYzMTA3dmEzUSt0TXp1NnpXRTV2anFHSWlPK01ZWW9tNnJIcWxwa3NJMEVjcExKbUV4d282bFdKZW5paGJTSGtPdTY2djU2d0l5Z1g1NDJzMkU4Ymd3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3NjQwMzg1CWZpbGU6Z3MtdGVzdC50eHQKMVpqQ2N2Tm5qVmZPT2JIaklrZnRDUzVibjhBYmF3cWErdFNjb2lERHVPL01jUVNKdkhXTXAzSVU0eDZLS0R3SWJua2oyVEU2T01ZWCtUVjR1WUh4RGc9PQo=";

    const SAMPLE_MANIFEST: &str = r#"{
  "version": "0.2.0",
  "pub_date": "2027-01-05T09:00:00Z",
  "notes": "Schnellere Suche und kleinere Fehlerbehebungen.",
  "platforms": {
    "windows-x86_64": {
      "signature": "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSbUlqTFZqQWF1OHYzMTA3dmEzUSt0TXp1NnpXRTV2anFHSWlPK01ZWW9tNnJIcWxwa3NJMEVjcExKbUV4d282bFdKZW5paGJTSGtPdTY2djU2d0l5Z1g1NDJzMkU4Ymd3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3NjQwMzg1CWZpbGU6Z3MtdGVzdC50eHQKMVpqQ2N2Tm5qVmZPT2JIaklrZnRDUzVibjhBYmF3cWErdFNjb2lERHVPL01jUVNKdkhXTXAzSVU0eDZLS0R3SWJua2oyVEU2T01ZWCtUVjR1WUh4RGc9PQo=",
      "url": "https://gotama-updates.pages.dev/files/0.2.0/Gotama_0.2.0_x64-setup.exe",
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    },
    "darwin-aarch64": {
      "url": "https://gotama-updates.pages.dev/files/0.2.0/Gotama_0.2.0_universal.dmg",
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    },
    "linux-x86_64": {
      "url": "https://gotama-updates.pages.dev/files/0.2.0/gotama_0.2.0_amd64.deb",
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    },
    "android-aarch64": {
      "url": "https://gotama-updates.pages.dev/files/0.2.0/Gotama-0.2.0-arm64.apk",
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "versionCode": 200
    }
  }
}"#;

    const SAMPLE_MANIFEST_SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSbUlqTFZqQWF1OGpWU1A2NUdZZDNSNWNKL0ZQVFFsOTduUEE0VWZKcTJOUFl0TGFaZ2dlVExjOS9BdlhZck9UVkMxQXFGQnJnREpqbEVIRTc3Qi8vcWxDelNDSHRsMHdnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3NjQwNzA5CWZpbGU6dGVzdC1tYW5pZmVzdC5qc29uCm5xODZib0lKVUE4V2taUnJpTEt6SE5RQVFzcW85ZHkvWkMyVEViZmQ4NzZBeUdsWEF0NUpUZ24xampPeFlZVTFzSHFjRlkyZlVuTFJLODFLbnlkcEJBPT0K";

    #[test]
    fn update_public_key_is_valid() {
        assert!(decode_public_key(UPDATE_PUBLIC_KEY).is_ok());
        assert!(decode_public_key(TEST_PUBKEY).is_ok());
    }

    #[test]
    fn version_compare_orders_releases_and_prereleases() {
        assert_eq!(compare_versions("0.2.0", "0.1.10"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.2.1", "0.2.0"), Some(Ordering::Greater));
        assert_eq!(compare_versions("1.0.0", "0.99.99"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.2.0", "0.2.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("0.1.10", "0.2.0"), Some(Ordering::Less));
        assert_eq!(compare_versions("0.2.0-beta.1", "0.2.0"), Some(Ordering::Less));
        assert_eq!(
            compare_versions("0.2.0-beta.2", "0.2.0-beta.1"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_versions("0.2.0", "0.2.0-rc.1"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.2", "0.2.0"), None);
        assert_eq!(compare_versions("0.2.0", "abc"), None);
        assert_eq!(compare_versions("0.2.0-", "0.2.0"), None);
    }

    #[test]
    fn valid_manifest_signature_is_accepted() {
        let manifest =
            parse_and_verify_manifest(SAMPLE_MANIFEST.as_bytes(), SAMPLE_MANIFEST_SIG, TEST_PUBKEY)
                .unwrap();
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.platforms.len(), 4);
        assert_eq!(
            manifest.platforms["android-aarch64"].version_code,
            Some(200)
        );
    }

    #[test]
    fn tampered_manifest_with_old_signature_is_rejected() {
        let tampered = SAMPLE_MANIFEST.replace("\"version\": \"0.2.0\"", "\"version\": \"9.9.9\"");
        assert_ne!(tampered, SAMPLE_MANIFEST);
        let error =
            parse_and_verify_manifest(tampered.as_bytes(), SAMPLE_MANIFEST_SIG, TEST_PUBKEY)
                .unwrap_err();
        assert_eq!(error, UpdateError::InvalidSignature);

        // Auch eine andere Signatur (für andere Daten) wird abgelehnt.
        let error = parse_and_verify_manifest(
            SAMPLE_MANIFEST.as_bytes(),
            TEST_ARTIFACT_SIG,
            TEST_PUBKEY,
        )
        .unwrap_err();
        assert_eq!(error, UpdateError::InvalidSignature);

        // Unlesbare Signatur.
        let error = parse_and_verify_manifest(SAMPLE_MANIFEST.as_bytes(), "kaputt", TEST_PUBKEY)
            .unwrap_err();
        assert_eq!(error, UpdateError::InvalidSignature);
    }

    #[test]
    fn forged_artifact_signature_is_rejected() {
        let payload = b"hi gotama";
        assert!(verify_minisign(payload, TEST_ARTIFACT_SIG, TEST_PUBKEY).is_ok());
        let forged = b"hi gotam!";
        assert_eq!(
            verify_minisign(forged, TEST_ARTIFACT_SIG, TEST_PUBKEY).unwrap_err(),
            UpdateError::InvalidSignature
        );
    }

    #[test]
    fn manifest_requires_valid_sha256_and_known_platform() {
        let manifest =
            parse_and_verify_manifest(SAMPLE_MANIFEST.as_bytes(), SAMPLE_MANIFEST_SIG, TEST_PUBKEY)
                .unwrap();

        let status = evaluate(&manifest, "0.1.10", "windows-x86_64", UPDATE_FILES_BASE).unwrap();
        assert!(status.available);
        assert_eq!(status.version.as_deref(), Some("0.2.0"));
        assert_eq!(status.action, "auto");
        assert_eq!(status.manual_url, None);
        assert_eq!(
            status.notes.as_deref(),
            Some("Schnellere Suche und kleinere Fehlerbehebungen.")
        );

        // Gleiche oder ältere Version: kein Update.
        let current = evaluate(&manifest, "0.2.0", "windows-x86_64", UPDATE_FILES_BASE).unwrap();
        assert!(!current.available);
        assert_eq!(current.version, None);
        let newer_local =
            evaluate(&manifest, "0.3.0", "windows-x86_64", UPDATE_FILES_BASE).unwrap();
        assert!(!newer_local.available);

        // macOS und Android: manueller Weg mit Download-Adresse.
        let mac = evaluate(&manifest, "0.1.10", "darwin-aarch64", UPDATE_FILES_BASE).unwrap();
        assert_eq!(mac.action, "browser");
        assert!(mac.manual_url.unwrap().ends_with(".dmg"));
        let android =
            evaluate(&manifest, "0.1.10", "android-aarch64", UPDATE_FILES_BASE).unwrap();
        assert_eq!(android.action, "browser");
        assert!(android.manual_url.unwrap().ends_with(".apk"));

        // Linux: Hinweis auf App-Zentrum bzw. apt.
        let linux = evaluate(&manifest, "0.1.10", "linux-x86_64", UPDATE_FILES_BASE).unwrap();
        assert!(linux.available);
        assert_eq!(linux.action, "apt");
        assert_eq!(linux.manual_url, None);

        // Unbekannte Plattform oder fehlender Eintrag.
        assert_eq!(
            evaluate(&manifest, "0.1.10", "plan9-x86_64", UPDATE_FILES_BASE).unwrap_err(),
            UpdateError::UnsupportedPlatform
        );
        let mut without_windows = manifest.clone();
        without_windows.platforms.remove("windows-x86_64");
        let missing =
            evaluate(&without_windows, "0.1.10", "windows-x86_64", UPDATE_FILES_BASE).unwrap();
        assert!(!missing.available);
    }

    #[test]
    fn manifest_rejects_foreign_download_hosts() {
        let manifest =
            parse_and_verify_manifest(SAMPLE_MANIFEST.as_bytes(), SAMPLE_MANIFEST_SIG, TEST_PUBKEY)
                .unwrap();
        let mut foreign = manifest.clone();
        foreign.platforms.get_mut("windows-x86_64").unwrap().url =
            format!("https://{}/files/0.2.0/Gotama_0.2.0_x64-setup.exe", "fremd.invalid");
        assert_eq!(
            evaluate(&foreign, "0.1.10", "windows-x86_64", UPDATE_FILES_BASE).unwrap_err(),
            UpdateError::InvalidUrl
        );

        // Manifest mit ungültiger Prüfsumme wird schon beim Einlesen abgelehnt.
        let mut broken: serde_json::Value = serde_json::from_str(SAMPLE_MANIFEST).unwrap();
        broken["platforms"]["windows-x86_64"]["sha256"] = serde_json::json!("nicht-hex");
        let broken_text = serde_json::to_string(&broken).unwrap();
        // Signatur passt nicht mehr, also zuerst Signaturfehler.
        assert_eq!(
            parse_and_verify_manifest(broken_text.as_bytes(), SAMPLE_MANIFEST_SIG, TEST_PUBKEY)
                .unwrap_err(),
            UpdateError::InvalidSignature
        );
        // Ohne Signaturprüfung (direkt konstruiert) bleibt die Prüfsummenregel.
        let mut manifest_with_bad_sha = manifest.clone();
        manifest_with_bad_sha
            .platforms
            .get_mut("windows-x86_64")
            .unwrap()
            .sha256 = Some("nicht-hex".to_string());
        assert_eq!(
            evaluate(
                &manifest_with_bad_sha,
                "0.1.10",
                "windows-x86_64",
                UPDATE_FILES_BASE
            )
            .unwrap_err(),
            UpdateError::InvalidManifest
        );
    }

    #[test]
    fn check_update_reads_manifest_and_signature_from_server() {
        let server = MockServer::start(vec![
            MockResponse::json(200, SAMPLE_MANIFEST),
            MockResponse::json(200, SAMPLE_MANIFEST_SIG),
        ]);
        let client = http_client(5).unwrap();
        let status = block_on(check_update(
            &client,
            &format!("{}/stable/latest.json", server.base_url()),
            &format!("{}/stable/latest.json.sig", server.base_url()),
            TEST_PUBKEY,
            "0.1.10",
            "windows-x86_64",
            UPDATE_FILES_BASE,
        ))
        .unwrap();
        assert!(status.available);
        assert_eq!(status.version.as_deref(), Some("0.2.0"));

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].path, "/stable/latest.json");
        assert_eq!(requests[1].path, "/stable/latest.json.sig");
        for request in requests {
            assert!(request.header("authorization").is_none());
            assert!(request.header("cookie").is_none());
            assert!(request.body.is_empty());
        }
    }

    #[test]
    fn check_update_rejects_tampered_manifest_from_server() {
        let tampered = SAMPLE_MANIFEST.replace("\"version\": \"0.2.0\"", "\"version\": \"9.9.9\"");
        let server = MockServer::start(vec![
            MockResponse::json(200, &tampered),
            MockResponse::json(200, SAMPLE_MANIFEST_SIG),
        ]);
        let client = http_client(5).unwrap();
        let error = block_on(check_update(
            &client,
            &format!("{}/stable/latest.json", server.base_url()),
            &format!("{}/stable/latest.json.sig", server.base_url()),
            TEST_PUBKEY,
            "0.1.10",
            "windows-x86_64",
            UPDATE_FILES_BASE,
        ))
        .unwrap_err();
        assert_eq!(error, UpdateError::InvalidSignature);
    }

    #[test]
    fn check_update_handles_server_errors_silently() {
        let server = MockServer::start(vec![MockResponse::empty(503)]);
        let client = http_client(5).unwrap();
        let error = block_on(check_update(
            &client,
            &format!("{}/stable/latest.json", server.base_url()),
            &format!("{}/stable/latest.json.sig", server.base_url()),
            TEST_PUBKEY,
            "0.1.10",
            "windows-x86_64",
            UPDATE_FILES_BASE,
        ))
        .unwrap_err();
        assert_eq!(error, UpdateError::Network);
    }

    #[test]
    fn download_rejects_wrong_checksum_and_accepts_verified_file() {
        let files_base = "https://gotama-updates.pages.dev/files/";
        let url = "https://gotama-updates.pages.dev/files/0.2.0/Gotama_0.2.0_x64-setup.exe";
        let good_sha = sha256_hex(b"hi gotama");
        let bad_sha = sha256_hex(b"anderer inhalt");

        // Falsche Prüfsumme: Datei wird verworfen.
        let server = MockServer::start(vec![MockResponse::json(200, "hi gotama")]);
        let client = http_client(5).unwrap();
        let error = block_on(download_artifact(
            &client,
            &format!("{}/files/0.2.0/setup.exe", server.base_url()),
            &bad_sha,
            Some(TEST_ARTIFACT_SIG),
            TEST_PUBKEY,
            &format!("{}/files/", server.base_url()),
        ))
        .unwrap_err();
        assert_eq!(error, UpdateError::InvalidChecksum);

        // Richtige Prüfsumme und gültige Signatur.
        let server = MockServer::start(vec![MockResponse::json(200, "hi gotama")]);
        let bytes = block_on(download_artifact(
            &client,
            &format!("{}/files/0.2.0/setup.exe", server.base_url()),
            &good_sha,
            Some(TEST_ARTIFACT_SIG),
            TEST_PUBKEY,
            &format!("{}/files/", server.base_url()),
        ))
        .unwrap();
        assert_eq!(bytes, b"hi gotama");

        // Richtige Prüfsumme, aber fremde/ungültige Signatur.
        let other_sha = sha256_hex(b"anderer inhalt");
        let server = MockServer::start(vec![MockResponse::json(200, "anderer inhalt")]);
        let error = block_on(download_artifact(
            &client,
            &format!("{}/files/0.2.0/setup.exe", server.base_url()),
            &other_sha,
            Some(TEST_ARTIFACT_SIG),
            TEST_PUBKEY,
            &format!("{}/files/", server.base_url()),
        ))
        .unwrap_err();
        assert_eq!(error, UpdateError::InvalidSignature);

        // Fremder Host wird gar nicht erst geladen.
        let foreign_url = format!("https://{}/Gotama.exe", "fremd.invalid");
        let error = block_on(download_artifact(
            &client,
            &foreign_url,
            &good_sha,
            Some(TEST_ARTIFACT_SIG),
            TEST_PUBKEY,
            files_base,
        ))
        .unwrap_err();
        assert_eq!(error, UpdateError::InvalidUrl);
        assert!(url.ends_with(".exe"));
    }
}
