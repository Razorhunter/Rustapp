use super::{
    AuthError, User,
    controller::{Login, authenticate},
    security as sec,
};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use sqlx::PgPool;

const TTL_SECONDS: i32 = 43200;

#[derive(serde::Serialize)]
pub(super) struct AccessToken {
    access_token: String,
    token_type: &'static str,
    expires_in: i32,
    user: User,
}

pub(super) async fn issue(
    State(db): State<PgPool>,
    Json(input): Json<Login>,
) -> Result<Json<AccessToken>, AuthError> {
    let (mut tx, user) = authenticate(&db, input).await?;
    let access_token = sec::token()?;
    sqlx::query("DELETE FROM api_tokens WHERE expires_at <= now()")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO api_tokens(token_hash,user_id,expires_at) VALUES($1,$2,now()+$3::int * interval '1 second')")
        .bind(sec::digest(&access_token)).bind(user.id).bind(TTL_SECONDS)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(AccessToken {
        access_token,
        token_type: "Bearer",
        expires_in: TTL_SECONDS,
        user,
    }))
}

fn unauthorized() -> Response {
    let mut response = AuthError(
        StatusCode::UNAUTHORIZED,
        "Token API tidak sah atau telah luput.",
    )
    .into_response();
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        header::HeaderValue::from_static("Bearer"),
    );
    response
}

fn bearer_hash(headers: &HeaderMap) -> Option<String> {
    let mut values = headers.get_all(header::AUTHORIZATION).iter();
    let (scheme, token) = values.next()?.to_str().ok()?.split_once(' ')?;
    if values.next().is_some() || !scheme.eq_ignore_ascii_case("Bearer") || !sec::valid_token(token)
    {
        return None;
    }
    Some(sec::digest(token))
}

/// Bearer-only guard. Browser cookies never authenticate this extractor.
pub struct ApiUser(pub User);

impl FromRequestParts<PgPool> for ApiUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, db: &PgPool) -> Result<Self, Response> {
        let hash = bearer_hash(&parts.headers).ok_or_else(unauthorized)?;
        sqlx::query_as::<_, User>("SELECT u.id,u.name,u.email FROM api_tokens t JOIN users u ON u.id=t.user_id WHERE t.token_hash=$1 AND t.expires_at>now()")
            .bind(hash).fetch_optional(db).await.map_err(|_| super::internal().into_response())?
            .map(Self).ok_or_else(unauthorized)
    }
}

pub(super) async fn me(super::ApiUser(user): super::ApiUser) -> Json<User> {
    Json(user)
}

pub(super) async fn revoke(
    State(db): State<PgPool>,
    headers: HeaderMap,
) -> Result<StatusCode, Response> {
    let hash = bearer_hash(&headers).ok_or_else(unauthorized)?;
    let result = sqlx::query("DELETE FROM api_tokens WHERE token_hash=$1 AND expires_at>now()")
        .bind(hash)
        .execute(&db)
        .await
        .map_err(|_| super::internal().into_response())?;
    if result.rows_affected() == 0 {
        return Err(unauthorized());
    }
    Ok(StatusCode::NO_CONTENT)
}
