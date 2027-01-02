use super::{AuthError, Message, User, internal, invalid, mail, security as sec};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sqlx::PgPool;

#[derive(Deserialize)]
pub struct Register {
    name: String,
    email: String,
    password: String,
    password_confirmation: String,
}
#[derive(Deserialize)]
pub struct Login {
    email: String,
    password: String,
}
#[derive(Deserialize)]
pub struct Forgot {
    email: String,
}
#[derive(Deserialize)]
pub struct Reset {
    token: String,
    password: String,
    password_confirmation: String,
}

async fn session(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: User,
    headers: &HeaderMap,
    status: StatusCode,
) -> Result<Response, AuthError> {
    // Rotate the session, including an existing authenticated browser session.
    if let Some(old) = sec::session_token(headers) {
        sqlx::query("DELETE FROM auth_sessions WHERE token_hash=$1")
            .bind(sec::digest(old))
            .execute(&mut **tx)
            .await?;
    }
    sqlx::query("DELETE FROM auth_sessions WHERE expires_at <= now()")
        .execute(&mut **tx)
        .await?;
    let token = sec::token()?;
    sqlx::query("INSERT INTO auth_sessions(token_hash,user_id,expires_at) VALUES($1,$2,now()+interval '12 hours')")
        .bind(sec::digest(&token)).bind(user.id).execute(&mut **tx).await?;
    Ok((
        status,
        [(
            header::SET_COOKIE,
            sec::cookie(&token, mail::secure_cookie(), false),
        )],
        Json(user),
    )
        .into_response())
}
pub async fn register(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<Register>,
) -> Result<Response, AuthError> {
    sec::csrf(&headers)?;
    sec::limit(&db, "register:global", 100).await?;
    let email = sec::email(&input.email)?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(invalid("Nama mesti 1 hingga 100 aksara."));
    }
    sec::password(&input.password, &input.password_confirmation)?;
    let hash = sec::hash_password(input.password).await?;
    let mut tx = db.begin().await?;
    let user = sqlx::query_as::<_, User>("INSERT INTO users(name,email,password_hash) VALUES($1,$2,$3) ON CONFLICT(email) DO NOTHING RETURNING id,name,email")
        .bind(name).bind(email).bind(hash).fetch_optional(&mut *tx).await?
        .ok_or_else(|| invalid("Pendaftaran tidak dapat diteruskan. Cuba log masuk atau reset kata laluan."))?;
    let response = session(&mut tx, user, &headers, StatusCode::CREATED).await?;
    tx.commit().await?;
    Ok(response)
}
pub async fn login(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<Login>,
) -> Result<Response, AuthError> {
    sec::csrf(&headers)?;
    let (mut tx, user) = authenticate(&db, input).await?;
    let response = session(&mut tx, user, &headers, StatusCode::OK).await?;
    tx.commit().await?;
    Ok(response)
}

// Keep the user lock until the session or API token is issued so reset cannot race login.
pub(super) async fn authenticate(
    db: &PgPool,
    input: Login,
) -> Result<(sqlx::Transaction<'static, sqlx::Postgres>, User), AuthError> {
    sec::limit(db, "login:global", 300).await?;
    let email = sec::email(&input.email)?;
    sec::limit(db, &format!("login:{email}"), 10).await?;
    if input.password.len() > 128 {
        return Err(invalid("Kata laluan terlalu panjang."));
    }
    let mut tx = db.begin().await?;
    let row: Option<(i64, String, String, String)> =
        sqlx::query_as("SELECT id,name,email,password_hash FROM users WHERE email=$1 FOR UPDATE")
            .bind(email)
            .fetch_optional(&mut *tx)
            .await?;
    let unauthorized = || {
        AuthError(
            StatusCode::UNAUTHORIZED,
            "E-mel atau kata laluan tidak tepat.",
        )
    };
    let Some((id, name, email, hash)) = row else {
        // Spend the same password-hashing work for an unknown email address.
        sec::hash_password(input.password).await?;
        return Err(unauthorized());
    };
    if !sec::verify(input.password, hash).await? {
        return Err(unauthorized());
    }
    Ok((tx, User { id, name, email }))
}

pub async fn me(super::AuthUser(user): super::AuthUser) -> Json<User> {
    Json(user)
}
pub async fn logout(State(db): State<PgPool>, headers: HeaderMap) -> Result<Response, AuthError> {
    sec::csrf(&headers)?;
    if let Some(token) = sec::session_token(&headers) {
        sqlx::query("DELETE FROM auth_sessions WHERE token_hash=$1")
            .bind(sec::digest(token))
            .execute(&db)
            .await?;
    }
    Ok((
        [(
            header::SET_COOKIE,
            sec::cookie("", mail::secure_cookie(), true),
        )],
        Json(Message {
            message: "Anda telah log keluar.",
        }),
    )
        .into_response())
}
pub async fn forgot(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<Forgot>,
) -> Result<Json<Message>, AuthError> {
    sec::csrf(&headers)?;
    sec::limit(&db, "forgot:global", 100).await?;
    let email = sec::email(&input.email)?;
    sec::limit(&db, &format!("forgot:{email}"), 3).await?;
    let id: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE email=$1")
        .bind(&email)
        .fetch_optional(&db)
        .await?;
    if let Some(id) = id {
        let token = sec::token()?;
        sqlx::query("INSERT INTO password_reset_tokens(user_id,token_hash,expires_at) VALUES($1,$2,now()+interval '30 minutes') ON CONFLICT(user_id) DO UPDATE SET token_hash=EXCLUDED.token_hash,expires_at=EXCLUDED.expires_at")
            .bind(id).bind(sec::digest(&token)).execute(&db).await?;
        // Never reveal account existence or tokens in HTTP responses/logs.
        // Await delivery so the task isn't lost during development restarts.
        if mail::send_reset(&email, &token).await.is_err() {
            eprintln!("auth: penghantaran e-mel reset gagal; semak konfigurasi SMTP.");
            sqlx::query("DELETE FROM password_reset_tokens WHERE token_hash=$1")
                .bind(sec::digest(&token))
                .execute(&db)
                .await?;
        }
    }
    Ok(Json(Message {
        message: "Jika e-mel berdaftar, pautan reset kata laluan akan dihantar. Semak peti masuk anda.",
    }))
}
pub async fn reset(
    State(db): State<PgPool>,
    headers: HeaderMap,
    Json(input): Json<Reset>,
) -> Result<Response, AuthError> {
    sec::csrf(&headers)?;
    sec::limit(&db, "reset:global", 100).await?;
    sec::password(&input.password, &input.password_confirmation)?;
    let bad_token = || invalid("Pautan reset tidak sah atau telah luput. Mohon pautan baharu.");
    if !sec::valid_token(&input.token) {
        return Err(bad_token());
    }
    let token_hash = sec::digest(&input.token);
    let mut tx = db.begin().await?;
    // Lock user first, as login does, then atomically consume the reset token.
    let id: Option<i64> = sqlx::query_scalar("SELECT u.id FROM users u JOIN password_reset_tokens r ON r.user_id=u.id WHERE r.token_hash=$1 AND r.expires_at>now() FOR UPDATE OF u")
        .bind(&token_hash).fetch_optional(&mut *tx).await?;
    let id = id.ok_or_else(bad_token)?;
    let consumed = sqlx::query(
        "DELETE FROM password_reset_tokens WHERE user_id=$1 AND token_hash=$2 AND expires_at>now()",
    )
    .bind(id)
    .bind(&token_hash)
    .execute(&mut *tx)
    .await?;
    if consumed.rows_affected() != 1 {
        return Err(bad_token());
    }
    let hash = sec::hash_password(input.password).await?;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM auth_sessions WHERE user_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM api_tokens WHERE user_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await.map_err(|_| internal())?;
    Ok((
        [(
            header::SET_COOKIE,
            sec::cookie("", mail::secure_cookie(), true),
        )],
        Json(Message {
            message: "Kata laluan berjaya ditukar. Sila log masuk semula.",
        }),
    )
        .into_response())
}
