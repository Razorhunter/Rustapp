use super::{AuthError, internal};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    transport::smtp::authentication::Credentials,
};
use std::{env, time::Duration};

pub fn secure_cookie() -> bool {
    env::var("APP_URL")
        .unwrap_or_default()
        .starts_with("https://")
}
pub async fn send_reset(email: &str, token: &str) -> Result<(), AuthError> {
    let url = env::var("APP_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
    let host = env::var("MAIL_HOST").map_err(|_| internal())?;
    let port = env::var("MAIL_PORT")
        .unwrap_or_else(|_| "587".into())
        .parse::<u16>()
        .map_err(|_| internal())?;
    let encryption = env::var("MAIL_ENCRYPTION").unwrap_or_else(|_| "starttls".into());
    let builder = match encryption.as_str() {
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&host).map_err(|_| internal())?,
        "starttls" => {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(|_| internal())?
        }
        // Unencrypted SMTP is only available for the local development inbox.
        "none" if matches!(host.as_str(), "mailpit" | "localhost" | "127.0.0.1") => {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
        }
        _ => return Err(internal()),
    };
    let mut builder = builder.port(port).timeout(Some(Duration::from_secs(10)));
    if let Some(username) = env::var("MAIL_USERNAME").ok().filter(|s| !s.is_empty()) {
        builder = builder.credentials(Credentials::new(
            username,
            env::var("MAIL_PASSWORD").map_err(|_| internal())?,
        ));
    }
    let from = env::var("MAIL_FROM_ADDRESS").unwrap_or_else(|_| "noreply@rustapp.test".into());
    let message = Message::builder().from(from.parse().map_err(|_| internal())?)
        .to(email.parse().map_err(|_| internal())?).subject("Tetapkan semula kata laluan Rustapp")
        .body(format!("Permintaan reset kata laluan telah diterima.\n\n{}{}{}\n\nPautan sah selama 30 minit dan hanya boleh digunakan sekali. Abaikan e-mel ini jika anda tidak membuat permintaan ini.", url.trim_end_matches('/'), "/reset-password#token=", token))
        .map_err(|_| internal())?;
    builder
        .build()
        .send(message)
        .await
        .map_err(|_| internal())?;
    Ok(())
}
