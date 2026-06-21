//! Optional, passphrase-based encryption of clip content.
//!
//! Design: pure Rust (no OpenSSL/SQLCipher, so it builds with just MSVC). The
//! key is derived from the user's passphrase with Argon2id and held only in
//! memory while unlocked. Sensitive *content* columns (text, html, preview,
//! window title, source URL) are sealed with XChaCha20-Poly1305 before they hit
//! SQLite. Structural metadata (category, tags, timestamps, counts, app name) and
//! image *files* on disk are NOT encrypted in this version — see the README.
//!
//! A process-wide cipher (set on unlock) keeps the storage layer simple: db code
//! calls `seal`/`open` without threading a key through every signature.

use argon2::Argon2;
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use once_cell::sync::Lazy;
use parking_lot::RwLock;
use rand::RngCore;
use std::sync::atomic::{AtomicBool, Ordering};

const NONCE_LEN: usize = 24;
const VERIFIER_TOKEN: &str = "contextclip-vault-v1";

#[derive(Clone)]
enum Cipher {
    None,
    Key([u8; 32]),
}

static CIPHER: Lazy<RwLock<Cipher>> = Lazy::new(|| RwLock::new(Cipher::None));
/// True when encryption is enabled but no key is loaded yet (i.e. locked).
static LOCKED: AtomicBool = AtomicBool::new(false);

/// Derive a 32-byte key from a passphrase + salt using Argon2id.
pub fn derive_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| e.to_string())?;
    Ok(key)
}

pub fn random_salt() -> [u8; 16] {
    let mut salt = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    salt
}

pub fn b64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub fn from_b64(s: &str) -> Result<Vec<u8>, String> {
    STANDARD.decode(s).map_err(|e| e.to_string())
}

/// Encrypt with a specific key. Output is base64(nonce || ciphertext).
pub fn seal_with(key: &[u8; 32], plaintext: &str) -> Result<String, String> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|e| e.to_string())?;
    let mut nonce = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), plaintext.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(b64(&out))
}

/// Decrypt a value produced by `seal_with`. Returns Err on wrong key/corruption.
pub fn open_with(key: &[u8; 32], stored: &str) -> Result<String, String> {
    let raw = from_b64(stored)?;
    if raw.len() < NONCE_LEN {
        return Err("ciphertext too short".into());
    }
    let (nonce, ct) = raw.split_at(NONCE_LEN);
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|e| e.to_string())?;
    let pt = cipher
        .decrypt(XNonce::from_slice(nonce), ct)
        .map_err(|_| "decryption failed (wrong passphrase?)".to_string())?;
    String::from_utf8(pt).map_err(|e| e.to_string())
}

/// A verifier blob proves a passphrase is correct without storing the key.
pub fn make_verifier(key: &[u8; 32]) -> Result<String, String> {
    seal_with(key, VERIFIER_TOKEN)
}

pub fn check_verifier(key: &[u8; 32], verifier: &str) -> bool {
    open_with(key, verifier).map(|t| t == VERIFIER_TOKEN).unwrap_or(false)
}

// --- Active (process-wide) cipher ---

pub fn set_active_key(key: [u8; 32]) {
    *CIPHER.write() = Cipher::Key(key);
    LOCKED.store(false, Ordering::SeqCst);
}

/// Clear the in-memory key. `still_enabled` marks the vault as locked (vs disabled).
pub fn clear_active(still_enabled: bool) {
    *CIPHER.write() = Cipher::None;
    LOCKED.store(still_enabled, Ordering::SeqCst);
}

pub fn is_encrypting() -> bool {
    matches!(*CIPHER.read(), Cipher::Key(_))
}

pub fn is_locked() -> bool {
    LOCKED.load(Ordering::SeqCst)
}

/// Seal using the active cipher. With no active key this is the identity, so
/// callers don't need to branch on whether encryption is on.
pub fn seal(plaintext: &str) -> String {
    match &*CIPHER.read() {
        Cipher::None => plaintext.to_string(),
        Cipher::Key(k) => seal_with(k, plaintext).unwrap_or_else(|_| plaintext.to_string()),
    }
}

/// Open using the active cipher. If the value isn't valid ciphertext (e.g. a
/// legacy plaintext row), it's returned unchanged.
pub fn open(stored: &str) -> String {
    match &*CIPHER.read() {
        Cipher::None => stored.to_string(),
        Cipher::Key(k) => open_with(k, stored).unwrap_or_else(|_| stored.to_string()),
    }
}

/// Convenience for Option columns.
pub fn seal_opt(v: &Option<String>) -> Option<String> {
    v.as_ref().map(|s| seal(s))
}
pub fn open_opt(v: Option<String>) -> Option<String> {
    v.map(|s| open(&s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_key() {
        let key = derive_key("correct horse", b"saltsaltsaltsalt").unwrap();
        let sealed = seal_with(&key, "my secret value").unwrap();
        assert_ne!(sealed, "my secret value");
        assert_eq!(open_with(&key, &sealed).unwrap(), "my secret value");
    }

    #[test]
    fn wrong_key_fails() {
        let k1 = derive_key("pass one", b"saltsaltsaltsalt").unwrap();
        let k2 = derive_key("pass two", b"saltsaltsaltsalt").unwrap();
        let sealed = seal_with(&k1, "secret").unwrap();
        assert!(open_with(&k2, &sealed).is_err());
    }

    #[test]
    fn verifier_roundtrip() {
        let key = derive_key("pw", b"saltsaltsaltsalt").unwrap();
        let v = make_verifier(&key).unwrap();
        assert!(check_verifier(&key, &v));
        let other = derive_key("nope", b"saltsaltsaltsalt").unwrap();
        assert!(!check_verifier(&other, &v));
    }

    #[test]
    fn nonce_makes_ciphertext_unique() {
        let key = derive_key("pw", b"saltsaltsaltsalt").unwrap();
        let a = seal_with(&key, "same").unwrap();
        let b = seal_with(&key, "same").unwrap();
        assert_ne!(a, b); // random nonce per call
        assert_eq!(open_with(&key, &a).unwrap(), "same");
        assert_eq!(open_with(&key, &b).unwrap(), "same");
    }
}
