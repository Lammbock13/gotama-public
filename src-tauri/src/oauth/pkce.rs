use crate::error::{AppResult, ErrorDto};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest, Sha256};

pub const VERIFIER_MIN_LEN: usize = 43;
pub const VERIFIER_MAX_LEN: usize = 128;

/// 32 zufällige Bytes ergeben 43 Zeichen in base64url ohne Füllzeichen. Das ist
/// die kleinstmögliche Länge nach RFC 7636.
const VERIFIER_BYTES: usize = 32;

/// PKCE-Paar nach RFC 7636 mit S256. Der Verifier bleibt im Arbeitsspeicher und
/// wird nur für den Code-Austausch verwendet.
#[derive(Clone)]
pub struct Pkce {
    verifier: String,
    challenge: String,
}

impl Pkce {
    pub fn generate() -> AppResult<Self> {
        let mut raw = [0u8; VERIFIER_BYTES];
        getrandom::fill(&mut raw)
            .map_err(|_| ErrorDto::new("internal"))?;
        let verifier = URL_SAFE_NO_PAD.encode(raw);
        Self::from_verifier(verifier)
    }

    pub fn from_verifier(verifier: impl Into<String>) -> AppResult<Self> {
        let verifier = verifier.into();
        validate_verifier(&verifier)?;
        let challenge = challenge_for(&verifier);
        Ok(Self {
            verifier,
            challenge,
        })
    }

    pub fn verifier(&self) -> &str {
        &self.verifier
    }

    pub fn challenge(&self) -> &str {
        &self.challenge
    }
}

/// BASE64URL(SHA-256(ASCII(verifier))) ohne Füllzeichen.
pub fn challenge_for(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// RFC 7636, Abschnitt 4.1: 43 bis 128 Zeichen aus `[A-Za-z0-9-._~]`.
pub fn is_valid_verifier(verifier: &str) -> bool {
    let length = verifier.len();
    if !(VERIFIER_MIN_LEN..=VERIFIER_MAX_LEN).contains(&length) {
        return false;
    }

    verifier.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
    })
}

pub fn validate_verifier(verifier: &str) -> AppResult<()> {
    if is_valid_verifier(verifier) {
        Ok(())
    } else {
        Err(ErrorDto::new("invalid_verifier"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_pair_matches_s256() {
        let pkce = Pkce::generate().unwrap();

        assert!(is_valid_verifier(pkce.verifier()));
        assert_eq!(pkce.verifier().len(), 43);
        assert_eq!(pkce.challenge(), challenge_for(pkce.verifier()));
        assert_eq!(pkce.challenge().len(), 43);
    }

    #[test]
    fn challenge_matches_rfc_7636_appendix_b() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

        assert!(is_valid_verifier(verifier));
        assert_eq!(challenge_for(verifier), expected);
    }

    #[test]
    fn challenge_is_unpadded_base64url() {
        let pkce = Pkce::generate().unwrap();

        for part in [pkce.verifier(), pkce.challenge()] {
            assert!(!part.contains('='));
            assert!(!part.contains('+'));
            assert!(!part.contains('/'));
        }
    }

    #[test]
    fn generated_pairs_differ() {
        let first = Pkce::generate().unwrap();
        let second = Pkce::generate().unwrap();

        assert_ne!(first.verifier(), second.verifier());
        assert_ne!(first.challenge(), second.challenge());
    }

    #[test]
    fn rejects_invalid_verifiers() {
        assert!(!is_valid_verifier(""));
        assert!(!is_valid_verifier("zu-kurz"));
        assert!(!is_valid_verifier(&"a".repeat(VERIFIER_MIN_LEN - 1)));
        assert!(!is_valid_verifier(&"a".repeat(VERIFIER_MAX_LEN + 1)));
        assert!(!is_valid_verifier(&"a".repeat(VERIFIER_MIN_LEN - 1).replace('a', "+")));
        assert!(is_valid_verifier(&"a".repeat(VERIFIER_MIN_LEN)));
        assert!(is_valid_verifier(&"a".repeat(VERIFIER_MAX_LEN)));
        assert!(is_valid_verifier("abc-._~ABC012345678901234567890123456789012345678"));
    }
}
