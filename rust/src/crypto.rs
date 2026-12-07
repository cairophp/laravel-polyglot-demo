//! Laravel Rust's encrypter and bcrypt on values of Laravel PHP's.

use std::sync::OnceLock;

use base64::Engine;
use laravel::crypt::{Cipher, Encrypter};
use serde::Deserialize;

use crate::runtime;

/// The encrypter of the shared APP_KEY.
fn encrypter() -> Result<&'static Encrypter, cairo::Error> {
    static E: OnceLock<Option<Encrypter>> = OnceLock::new();
    E.get_or_init(|| {
        let key = std::env::var("APP_KEY").ok()?;
        let raw = base64::engine::general_purpose::STANDARD
            .decode(key.strip_prefix("base64:")?)
            .ok()?;
        Encrypter::new(raw, Cipher::Aes256Cbc).ok()
    })
    .as_ref()
    .ok_or_else(|| cairo::Error::new("key", "APP_KEY is not a key for aes-256-cbc"))
}

#[derive(Deserialize)]
pub struct Payload {
    value: String,
}

/// Reads what PHP's `Crypt::encryptString()` wrote.
pub fn decrypt(input: Payload) -> Result<String, cairo::Error> {
    encrypter()?
        .decrypt_string(&input.value)
        .map_err(|_| cairo::Error::new("invalid", "the payload does not decrypt with APP_KEY"))
}

/// Writes what PHP's `Crypt::decryptString()` reads.
pub fn encrypt(input: Payload) -> Result<String, cairo::Error> {
    encrypter()?
        .encrypt_string(&input.value)
        .map_err(|_| cairo::Error::new("internal", "encryption failed"))
}

#[derive(Deserialize)]
pub struct Password {
    password: String,
    hashed: String,
}

/// Laravel Rust's bcrypt check on a hash of PHP's `Hash::make()`. Bcrypt
/// takes tens of milliseconds, so this waits beside the PHP thread.
pub fn check(_ctx: &cairo::Context, input: Password) -> Result<bool, cairo::Error> {
    Ok(runtime().block_on(laravel::hash::check(&input.password, &input.hashed)))
}
