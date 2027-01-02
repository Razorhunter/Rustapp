mod api;
pub use api::ApiUser;
mod controller;
mod mail;
pub mod routes;
mod security;
pub mod web;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
}

#[derive(Serialize)]
pub struct Message {
    pub message: &'static str,
}
pub struct AuthError(pub StatusCode, pub &'static str);
impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        (self.0, Json(Message { message: self.1 })).into_response()
    }
}
impl From<sqlx::Error> for AuthError {
    fn from(_: sqlx::Error) -> Self {
        internal()
    }
}
pub fn internal() -> AuthError {
    AuthError(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Permintaan tidak dapat diproses. Cuba lagi.",
    )
}
pub fn invalid(message: &'static str) -> AuthError {
    AuthError(StatusCode::UNPROCESSABLE_ENTITY, message)
}

/// Add `AuthUser(user): AuthUser` to an API handler to require a valid session.
pub struct AuthUser(pub User);
impl axum::extract::FromRequestParts<sqlx::PgPool> for AuthUser {
    type Rejection = AuthError;
    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &sqlx::PgPool,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self(security::current_user(state, &parts.headers).await?))
    }
}
