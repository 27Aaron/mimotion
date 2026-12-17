use std::cell::RefCell;

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use anyhow::{Context, bail};
use sha2::{Digest, Sha256};

use crate::config::Config;

const FORMAT_VERSION: &str = "v1";

struct CachedKey {
    raw_hex: String,
    cipher: Aes256Gcm,
    key_id: String,
}

thread_local! {
    static KEY_CACHE: RefCell<Option<CachedKey>> = const { RefCell::new(None) };
}

fn with_cached_key<T>(
    config: &Config,
    f: impl FnOnce(&Aes256Gcm, &str) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    KEY_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let needs_rebuild = match slot.as_ref() {
            Some(cached) => cached.raw_hex != config.encryption_key,
            None => true,
        };
        if needs_rebuild {
            let mut key = [0_u8; 32];
            if config.encryption_key.len() != 64 {
                bail!("ENCRYPTION_KEY 必须解码为 32 字节");
            }
            hex::decode_to_slice(&config.encryption_key, &mut key)
                .context("ENCRYPTION_KEY 不是有效十六进制")?;
            let cipher =
                Aes256Gcm::new_from_slice(&key).expect("AES-256-GCM accepts a 32-byte key");
            let id = compute_key_id(&config.encryption_key);
            *slot = Some(CachedKey {
                raw_hex: config.encryption_key.clone(),
                cipher,
                key_id: id,
            });
        }
        let cached = slot.as_ref().expect("cached key just initialized");
        f(&cached.cipher, &cached.key_id)
    })
}

pub fn encrypt(config: &Config, plaintext: &str) -> anyhow::Result<(String, String)> {
    with_cached_key(config, |cipher, cached_key_id| {
        let iv: [u8; 12] = rand::random();
        let nonce = Nonce::from(iv);
        let ciphertext = cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|_| anyhow::anyhow!("加密失败"))?;

        let mut encoded = String::with_capacity(
            FORMAT_VERSION.len() + 1 + cached_key_id.len() + 1 + ciphertext.len() * 2,
        );
        encoded.push_str(FORMAT_VERSION);
        encoded.push(':');
        encoded.push_str(cached_key_id);
        encoded.push(':');
        push_hex(&mut encoded, &ciphertext);

        let mut iv_hex = String::with_capacity(24);
        push_hex(&mut iv_hex, &iv);
        Ok((encoded, iv_hex))
    })
}

pub fn decrypt(config: &Config, encrypted: &str, iv_hex: &str) -> anyhow::Result<String> {
    let (payload, expected_key_id) = if let Some((version, rest)) = encrypted.split_once(':') {
        if version != FORMAT_VERSION {
            bail!("不支持的加密数据版本");
        }
        let (key_id, payload) = rest.split_once(':').context("加密数据格式无效")?;
        (payload, Some(key_id))
    } else {
        (encrypted, None)
    };

    with_cached_key(config, |cipher, cached_key_id| {
        if expected_key_id.is_some_and(|value| value != cached_key_id) {
            bail!("当前 ENCRYPTION_KEY 与凭据不匹配");
        }

        if iv_hex.len() != 24 {
            bail!("加密 IV 长度无效");
        }
        let mut iv = [0_u8; 12];
        hex::decode_to_slice(iv_hex, &mut iv).context("加密 IV 格式无效")?;
        let ciphertext = hex::decode(payload).context("加密数据格式无效")?;
        let nonce = Nonce::from(iv);
        let plaintext = cipher
            .decrypt(&nonce, ciphertext.as_ref())
            .map_err(|_| anyhow::anyhow!("解密失败"))?;

        String::from_utf8(plaintext).context("解密后的数据不是 UTF-8")
    })
}

pub fn key_id(config: &Config) -> String {
    compute_key_id(&config.encryption_key)
}

fn compute_key_id(encryption_key: &str) -> String {
    let mut lower = [0_u8; 64];
    let bytes = encryption_key.as_bytes();
    let digest = if bytes.len() == 64 {
        for (dst, &src) in lower.iter_mut().zip(bytes) {
            *dst = src.to_ascii_lowercase();
        }
        Sha256::digest(lower)
    } else {
        let normalized = encryption_key.to_ascii_lowercase();
        Sha256::digest(normalized.as_bytes())
    };
    let mut out = String::with_capacity(12);
    push_hex(&mut out, &digest[..6]);
    out
}

#[inline]
fn push_hex(out: &mut String, bytes: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.reserve(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
}

#[cfg(test)]
mod tests;
