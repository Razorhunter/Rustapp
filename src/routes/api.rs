use super::health;
use crate::modules::items;
use axum::{
    Json, Router,
    http::StatusCode,
    response::IntoResponse,
    routing::{any, get},
};
use sqlx::PgPool;

pub fn router() -> Router<PgPool> {
    let api = Router::new()
        .route("/", any(not_found))
        .route("/health", get(health::check))
        .merge(items::routes::router())
        .merge(crate::modules::auth::routes::router());
    api.fallback(not_found)
}

#[derive(serde::Serialize)]
struct ErrorMessage {
    message: &'static str,
}

pub(super) async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorMessage {
            message: "Endpoint tidak ditemui.",
        }),
    )
}
