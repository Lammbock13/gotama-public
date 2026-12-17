use crate::error::{AppResult, ErrorDto};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use std::time::{Duration, Instant};

/// Der State-Wert ist höchstens 10 Minuten gültig (GOOGLE-OAUTH-SETUP.md).
pub const STATE_TTL: Duration = Duration::from_secs(600);

/// 32 zufällige Bytes: deutlich über den geforderten 30 Zeichen.
const STATE_BYTES: usize = 32;

/// Einmaliger State-Wert für einen einzelnen Autorisierungsvorgang.
pub struct FlowState {
    value: String,
    created: Instant,
}

impl FlowState {
    pub fn generate() -> AppResult<Self> {
        Ok(Self {
            value: random_token(STATE_BYTES)?,
            created: Instant::now(),
        })
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    #[cfg(test)]
    pub fn created_at(&self) -> Instant {
        self.created
    }

    pub fn is_expired(&self) -> bool {
        self.is_expired_at(Instant::now())
    }

    pub fn is_expired_at(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.created) > STATE_TTL
    }

    /// Vergleicht ohne frühen Abbruch, damit die Laufzeit nichts verrät.
    #[cfg(test)]
    pub fn matches(&self, candidate: &str) -> bool {
        constant_time_eq(self.value.as_bytes(), candidate.as_bytes())
    }
}

pub fn random_token(bytes: usize) -> AppResult<String> {
    if bytes == 0 {
        return Err(ErrorDto::new("internal"));
    }

    let mut raw = vec![0u8; bytes];
    getrandom::fill(&mut raw)
        .map_err(|_| ErrorDto::new("internal"))?;
    Ok(URL_SAFE_NO_PAD.encode(raw))
}

pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_random_and_long_enough() {
        let first = FlowState::generate().unwrap();
        let second = FlowState::generate().unwrap();

        assert!(first.value().len() >= 40);
        assert!(!first.value().contains('='));
        assert_ne!(first.value(), second.value());
    }

    #[test]
    fn state_accepts_only_the_exact_value() {
        let state = FlowState::generate().unwrap();

        assert!(state.matches(state.value()));
        assert!(!state.matches(""));
        assert!(!state.matches(&state.value().to_uppercase()));
        assert!(!state.matches(&format!("{}x", state.value())));
        assert!(!state.matches(&state.value()[..state.value().len() - 1]));
    }

    #[test]
    fn state_expires_after_ten_minutes() {
        let state = FlowState::generate().unwrap();
        let created = state.created_at();

        assert!(!state.is_expired_at(created + Duration::from_secs(599)));
        assert!(state.is_expired_at(created + Duration::from_secs(601)));
    }

    #[test]
    fn constant_time_compare_handles_different_lengths() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(!constant_time_eq(b"", b"a"));
    }
}
