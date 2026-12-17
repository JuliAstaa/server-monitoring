//! AES-256-GCM for the Proxmox token secret stored through Settings. The key comes from
//! `CALM_MASTER_KEY` (32 bytes, base64); every write uses a fresh random 96-bit nonce.

use std::fmt;

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, Generate, Key, KeyInit},
};
use base64::Engine;
use secrecy::{ExposeSecret, SecretString};

pub struct MasterKey(Aes256Gcm);

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MasterKey(..)")
    }
}

/// The stored form: ciphertext (with the GCM tag appended) and its 12-byte nonce.
pub struct Sealed {
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
}

impl MasterKey {
    pub fn from_base64(encoded: &SecretString) -> Result<Self, String> {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(encoded.expose_secret().trim())
            .map_err(|_| {
                "CALM_MASTER_KEY is not valid base64 (generate one with: openssl rand -base64 32)."
                    .to_owned()
            })?;
        let key = Key::<Aes256Gcm>::try_from(raw.as_slice()).map_err(|_| {
            format!(
                "CALM_MASTER_KEY must decode to 32 bytes, not {}.",
                raw.len()
            )
        })?;
        Ok(Self(Aes256Gcm::new(&key)))
    }

    pub fn seal(&self, secret: &SecretString) -> Result<Sealed, String> {
        let nonce = Nonce::generate();
        let ciphertext = self
            .0
            .encrypt(&nonce, secret.expose_secret().as_bytes())
            .map_err(|_| "encryption failed".to_owned())?;
        Ok(Sealed {
            ciphertext,
            nonce: nonce.to_vec(),
        })
    }

    /// Fails when the key changed since the secret was stored (or the row was tampered with).
    pub fn open(&self, ciphertext: &[u8], nonce: &[u8]) -> Result<SecretString, String> {
        let nonce =
            Nonce::try_from(nonce).map_err(|_| "stored nonce has the wrong length".to_owned())?;
        let plain = self.0.decrypt(&nonce, ciphertext).map_err(|_| {
            "The stored token secret cannot be decrypted: CALM_MASTER_KEY differs from the key it was saved with."
                .to_owned()
        })?;
        String::from_utf8(plain)
            .map(SecretString::from)
            .map_err(|_| "stored secret is not UTF-8".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(b: u8) -> MasterKey {
        let encoded = base64::engine::general_purpose::STANDARD.encode([b; 32]);
        MasterKey::from_base64(&SecretString::from(encoded)).unwrap()
    }

    #[test]
    fn round_trip_with_fresh_nonces() {
        let k = key(7);
        let secret = SecretString::from("00000000-aaaa-bbbb-cccc-000000000000");
        let a = k.seal(&secret).unwrap();
        let b = k.seal(&secret).unwrap();
        assert_eq!(a.nonce.len(), 12);
        assert_ne!(a.nonce, b.nonce, "nonce is never reused");
        assert_ne!(a.ciphertext, b.ciphertext);
        assert!(!String::from_utf8_lossy(&a.ciphertext).contains("aaaa"));
        assert_eq!(
            k.open(&a.ciphertext, &a.nonce).unwrap().expose_secret(),
            secret.expose_secret()
        );
    }

    #[test]
    fn wrong_key_or_tampering_fails() {
        let sealed = key(1).seal(&SecretString::from("x")).unwrap();
        assert!(
            key(2)
                .open(&sealed.ciphertext, &sealed.nonce)
                .unwrap_err()
                .contains("CALM_MASTER_KEY")
        );
        let mut bad = sealed.ciphertext.clone();
        bad[0] ^= 1;
        assert!(key(1).open(&bad, &sealed.nonce).is_err());
    }

    #[test]
    fn key_format_is_checked() {
        assert!(
            MasterKey::from_base64(&SecretString::from("not base64!"))
                .unwrap_err()
                .contains("base64")
        );
        let short = base64::engine::general_purpose::STANDARD.encode([0u8; 16]);
        assert!(
            MasterKey::from_base64(&SecretString::from(short))
                .unwrap_err()
                .contains("32 bytes")
        );
        assert!(!format!("{:?}", key(3)).contains('3'));
    }
}
