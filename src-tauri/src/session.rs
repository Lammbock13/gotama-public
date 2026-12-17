use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::Mutex as AsyncMutex;

/// Access-Tokens werden fünf Minuten vor Ablauf erneuert.
const REFRESH_MARGIN: Duration = Duration::from_secs(300);
const DEFAULT_LIFETIME: Duration = Duration::from_secs(3600);

struct CachedAccess {
    value: String,
    expires_at: Instant,
}

/// Arbeitsspeicher der laufenden Sitzung. Hier liegt kein dauerhafter Wert.
pub struct Session {
    access: Mutex<Option<CachedAccess>>,
    fallback_refresh: Mutex<Option<String>>,
    refresh_guard: AsyncMutex<()>,
    reauth_required: AtomicBool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Session")
            .field("access", &self.access.lock().map(|value| value.is_some()))
            .field(
                "fallback_refresh",
                &self
                    .fallback_refresh
                    .lock()
                    .map(|value| value.as_ref().map(|_| "[vertraulich]")),
            )
            .field("reauth_required", &self.reauth_required.load(Ordering::Relaxed))
            .finish()
    }
}

impl Session {
    pub fn new() -> Self {
        Self {
            access: Mutex::new(None),
            fallback_refresh: Mutex::new(None),
            refresh_guard: AsyncMutex::new(()),
            reauth_required: AtomicBool::new(false),
        }
    }

    pub fn cached_access(&self) -> Option<String> {
        let guard = self.access.lock().ok()?;
        let cached = guard.as_ref()?;

        if Instant::now() + REFRESH_MARGIN >= cached.expires_at {
            return None;
        }

        Some(cached.value.clone())
    }

    pub fn set_access(&self, token: &str, expires_in: Option<u64>) {
        let lifetime = expires_in
            .map(Duration::from_secs)
            .filter(|value| !value.is_zero())
            .unwrap_or(DEFAULT_LIFETIME);

        let expires_at = Instant::now() + lifetime.saturating_sub(REFRESH_MARGIN.min(lifetime / 2));

        if let Ok(mut guard) = self.access.lock() {
            *guard = Some(CachedAccess {
                value: token.to_string(),
                expires_at,
            });
        }
    }

    pub fn invalidate_access(&self) {
        if let Ok(mut guard) = self.access.lock() {
            *guard = None;
        }
    }

    pub fn refresh_guard(&self) -> &AsyncMutex<()> {
        &self.refresh_guard
    }

    /// Refresh-Token nur für die laufende Sitzung, wenn kein Schlüsselspeicher
    /// verfügbar ist. Das ist kein dauerhafter Rückfall.
    pub fn fallback_refresh(&self) -> Option<String> {
        self.fallback_refresh.lock().ok().and_then(|value| value.clone())
    }

    pub fn set_fallback_refresh(&self, token: Option<&str>) {
        if let Ok(mut guard) = self.fallback_refresh.lock() {
            *guard = token.map(str::to_string);
        }
    }

    pub fn set_reauth_required(&self, required: bool) {
        self.reauth_required.store(required, Ordering::Relaxed);
    }

    pub fn reauth_required(&self) -> bool {
        self.reauth_required.load(Ordering::Relaxed)
    }

    pub fn clear(&self) {
        self.invalidate_access();
        if let Ok(mut guard) = self.fallback_refresh.lock() {
            *guard = None;
        }
        self.set_reauth_required(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_access_token_until_margin() {
        let session = Session::new();

        assert!(session.cached_access().is_none());
        session.set_access("access-value", Some(3600));
        assert_eq!(session.cached_access().as_deref(), Some("access-value"));
    }

    #[test]
    fn short_lived_tokens_are_not_reused() {
        let session = Session::new();
        session.set_access("access-value", Some(30));

        assert!(session.cached_access().is_none());
    }

    #[test]
    fn invalidate_drops_cached_token() {
        let session = Session::new();
        session.set_access("access-value", Some(3600));
        session.invalidate_access();

        assert!(session.cached_access().is_none());
    }

    #[test]
    fn fallback_refresh_is_memory_only() {
        let session = Session::new();

        assert!(session.fallback_refresh().is_none());
        session.set_fallback_refresh(Some("refresh-value"));
        assert_eq!(session.fallback_refresh().as_deref(), Some("refresh-value"));
        session.set_fallback_refresh(None);
        assert!(session.fallback_refresh().is_none());
    }

    #[test]
    fn clear_removes_every_value() {
        let session = Session::new();
        session.set_access("access-value", Some(3600));
        session.set_fallback_refresh(Some("refresh-value"));
        session.set_reauth_required(true);

        session.clear();

        assert!(session.cached_access().is_none());
        assert!(session.fallback_refresh().is_none());
        assert!(!session.reauth_required());
    }

    #[test]
    fn debug_output_hides_values() {
        let session = Session::new();
        session.set_access("access-value", Some(3600));
        session.set_fallback_refresh(Some("refresh-value"));

        let debug = format!("{session:?}");

        assert!(!debug.contains("access-value"));
        assert!(!debug.contains("refresh-value"));
    }
}
