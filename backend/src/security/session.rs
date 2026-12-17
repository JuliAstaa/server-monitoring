//! Session tokens: 256 random bits in an HttpOnly cookie; the database stores only SHA-256
//! of the token, so a database leak does not hand out live sessions.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

pub const COOKIE: &str = "calm_session";
pub const IDLE: Duration = Duration::from_secs(12 * 3600);
pub const ABSOLUTE: Duration = Duration::from_secs(7 * 24 * 3600);

pub struct NewToken {
    /// Goes into the cookie, never stored.
    pub token: String,
    pub hash: Vec<u8>,
}

pub fn new_token() -> NewToken {
    let bytes: [u8; 32] = rand::random();
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_token(&token);
    NewToken { token, hash }
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// `Secure` everywhere except development over plain http://localhost.
pub fn set_cookie(token: &str, secure: bool) -> String {
    format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        ABSOLUTE.as_secs(),
        if secure { "; Secure" } else { "" }
    )
}

pub fn clear_cookie(secure: bool) -> String {
    format!(
        "{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
        if secure { "; Secure" } else { "" }
    )
}

/// The session token from a `Cookie` header, if present and well-formed.
pub fn from_cookie_header(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v)
        .filter(|v| {
            v.len() == 43
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_and_only_hashes_are_kept() {
        let a = new_token();
        let b = new_token();
        assert_ne!(a.token, b.token);
        assert_eq!(a.token.len(), 43);
        assert_eq!(a.hash.len(), 32);
        assert_eq!(hash_token(&a.token), a.hash);
    }

    #[test]
    fn cookie_round_trip_and_attributes() {
        let t = new_token().token;
        let c = set_cookie(&t, true);
        assert!(c.contains("HttpOnly") && c.contains("SameSite=Lax") && c.contains("Secure"));
        assert!(!set_cookie(&t, false).contains("Secure"));
        assert_eq!(
            from_cookie_header(&format!("theme=dark; {COOKIE}={t}; x=1")),
            Some(t.as_str())
        );
        assert_eq!(from_cookie_header("calm_session=../../etc"), None);
        assert_eq!(from_cookie_header("other=1"), None);
    }
}
