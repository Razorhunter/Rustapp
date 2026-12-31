use super::{AuthError, User, internal, invalid};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::http::{HeaderMap, StatusCode};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

pub const COOKIE: &str = "rustapp_session";
pub fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
pub fn token() -> Result<String, AuthError> {
    let mut bytes = [0u8; 32];
    OsRng.try_fill_bytes(&mut bytes).map_err(|_| internal())?;
    Ok(bytes.iter().map(|v| format!("{v:02x}")).collect())
}
pub fn valid_token(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn email(value: &str) -> Result<String, AuthError> {
    let value = value.trim().to_ascii_lowercase();
    if value.len() > 254 || !value.is_ascii() || value.parse::<lettre::Address>().is_err() {
        return Err(invalid("Alamat e-mel tidak sah."));
    }
    Ok(value)
}
pub fn password(value: &str, confirmation: &str) -> Result<(), AuthError> {
    if value.chars().count() < 12 || value.len() > 128 {
        return Err(invalid(
            "Kata laluan mesti 12 hingga 128 bait (sekurang-kurangnya 12 aksara).",
        ));
    }
    if value != confirmation {
        return Err(invalid("Pengesahan kata laluan tidak sepadan."));
    }
    Ok(())
}
pub async fn hash_password(value: String) -> Result<String, AuthError> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(value.as_bytes(), &salt)
            .map(|v| v.to_string())
            .map_err(|_| internal())
    })
    .await
    .map_err(|_| internal())?
}
pub async fn verify(value: String, hash: String) -> Result<bool, AuthError> {
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&hash).map_err(|_| internal())?;
        Ok(Argon2::default()
            .verify_password(value.as_bytes(), &parsed)
            .is_ok())
    })
    .await
    .map_err(|_| internal())?
}
// JSON + custom header forces a CORS preflight for cross-origin writes. No CORS
// allowance is installed. Reject cross-origin browser fetches explicitly too.
pub fn csrf(headers: &HeaderMap) -> Result<(), AuthError> {
    if headers
        .get("x-requested-with")
        .and_then(|v| v.to_str().ok())
        != Some("Rustapp")
        || headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) == Some("cross-site")
    {
        return Err(AuthError(StatusCode::FORBIDDEN, "Permintaan tidak sah."));
    }
    Ok(())
}
pub fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("cookie")?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| {
            let (key, value) = part.trim().split_once('=')?;
            (key == COOKIE && valid_token(value)).then_some(value)
        })
}
pub async fn current_user(db: &PgPool, headers: &HeaderMap) -> Result<User, AuthError> {
    let unauthorized = || AuthError(StatusCode::UNAUTHORIZED, "Sila log masuk dahulu.");
    let token = session_token(headers).ok_or_else(unauthorized)?;
    sqlx::query_as::<_, User>("SELECT u.id,u.name,u.email FROM users u JOIN auth_sessions s ON s.user_id=u.id WHERE s.token_hash=$1 AND s.expires_at>now()")
        .bind(digest(token)).fetch_optional(db).await?.ok_or_else(unauthorized)
}
pub fn cookie(value: &str, secure: bool, clear: bool) -> String {
    format!(
        "{COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        if clear { 0 } else { 43200 },
        if secure { "; Secure" } else { "" }
    )
}
// PostgreSQL counter is shared by all app instances. Limits apply per email and
// globally; do not trust arbitrary X-Forwarded-For values as a client identity.
pub async fn limit(db: &PgPool, key: &str, max: i32) -> Result<(), AuthError> {
    sqlx::query("DELETE FROM auth_rate_limits WHERE expires_at < now()")
        .execute(db)
        .await?;
    let count: i32 = sqlx::query_scalar("INSERT INTO auth_rate_limits(key,attempts,expires_at) VALUES($1,1,now()+interval '15 minutes') ON CONFLICT(key) DO UPDATE SET attempts=auth_rate_limits.attempts+1 RETURNING attempts")
        .bind(digest(key)).fetch_one(db).await?;
    if count > max {
        return Err(AuthError(
            StatusCode::TOO_MANY_REQUESTS,
            "Terlalu banyak cubaan. Cuba semula selepas 15 minit.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn password_round_trip() {
        let hash = hash_password("a long password 123".into())
            .await
            .unwrap_or_else(|_| panic!("hash"));
        assert!(hash.starts_with("$argon2id$"));
        assert!(
            verify("a long password 123".into(), hash.clone())
                .await
                .unwrap_or(false)
        );
        assert!(!verify("wrong".into(), hash).await.unwrap_or(true));
    }
    #[test]
    fn validation_and_csrf() {
        assert!(password("short", "short").is_err());
        assert!(password("long password 123", "mismatch").is_err());
        assert!(email("bad\r\n@example.com").is_err());
        assert_eq!(
            email(" User@Example.com ").ok().as_deref(),
            Some("user@example.com")
        );
        assert!(csrf(&HeaderMap::new()).is_err());
        let mut headers = HeaderMap::new();
        headers.insert("x-requested-with", "Rustapp".parse().unwrap());
        assert!(csrf(&headers).is_ok());
        headers.insert("sec-fetch-site", "cross-site".parse().unwrap());
        assert!(csrf(&headers).is_err());
        let value = token().unwrap_or_default();
        assert!(valid_token(&value));
        assert_ne!(value, digest(&value));
        assert!(cookie(&value, true, false).contains("; Secure"));
    }
}
