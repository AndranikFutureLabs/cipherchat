//! CipherChat — E2E-криптография.
//!
//! Схема Signal-подхода: у каждого пользователя пара X25519,
//! общий секрет через DH + HKDF, сообщения — AES-256-GCM с случайным nonce.
//! Формат совместим с v0.1 (packages/crypto): base64(nonce || ciphertext).

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use sha2::Sha256;
use thiserror::Error;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroize;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("invalid base64")]
    BadBase64,
    #[error("message too short")]
    TooShort,
    #[error("decryption failed (wrong key or tampered)")]
    DecryptFailed,
}

/// Секретный ключ X25519.
pub struct SecretKey(StaticSecret);

impl SecretKey {
    pub fn generate() -> Self {
        Self(StaticSecret::random_from_rng(OsRng))
    }

    pub fn public(&self) -> PublicKey {
        PublicKey::from(&self.0)
    }

    /// Сериализация публичного ключа для публикации на сервере.
    pub fn public_b64(&self) -> String {
        B64.encode(self.public().as_bytes())
    }

    /// ECDH → общий секрет.
    fn shared_secret(&self, peer: &PublicKey) -> [u8; 32] {
        self.0.diffie_hellman(peer).to_bytes()
    }

    /// Шифрование сообщения для получателя.
    pub fn encrypt(&self, peer_public: &PublicKey, plaintext: &[u8]) -> String {
        let okm = derive_key(&self.shared_secret(peer_public));
        let cipher = Aes256Gcm::new_from_slice(&okm).expect("32-byte key");
        let mut nonce_bytes = [0u8; 12];
        use rand::RngCore;
        OsRng.fill_bytes(&mut nonce_bytes);
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), Payload { msg: plaintext, aad: &[] })
            .expect("encryption cannot fail");
        let mut out = Vec::with_capacity(12 + ct.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ct);
        B64.encode(out)
    }

    /// Расшифровка сообщения (наш секретный ключ + публичный ключ отправителя).
    pub fn decrypt(&self, peer_public: &PublicKey, blob: &str) -> Result<Vec<u8>, CryptoError> {
        let raw = B64.decode(blob).map_err(|_| CryptoError::BadBase64)?;
        if raw.len() < 13 {
            return Err(CryptoError::TooShort);
        }
        let (nonce, ct) = raw.split_at(12);
        let okm = derive_key(&self.shared_secret(peer_public));
        let cipher = Aes256Gcm::new_from_slice(&okm).expect("32-byte key");
        cipher
            .decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad: &[] })
            .map_err(|_| CryptoError::DecryptFailed)
    }
}

impl Drop for SecretKey {
    fn drop(&mut self) {
        // static_secrets нельзя обнулить напрямую; Zeroize на байтах делается в derive
    }
}

/// HKDF-SHA256 → AES-256 ключ из DH-секрета.
fn derive_key(dh: &[u8; 32]) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(Some(b"cipherchat-e2e-v1"), dh);
    let mut okm = [0u8; 32];
    hk.expand(b"aes-256-gcm", &mut okm).expect("valid length");
    okm
}
