use super::controller;
use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
};
use sqlx::PgPool;

pub async fn private_response(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
        .headers_mut()
        .insert("referrer-policy", "no-referrer".parse().unwrap());
    response
        .headers_mut()
        .insert("x-content-type-options", "nosniff".parse().unwrap());
    response
}
pub fn router() -> Router<PgPool> {
    Router::new()
        .route(
            "/auth/token",
            post(super::api::issue).delete(super::api::revoke),
        )
        .route("/auth/token/me", get(super::api::me))
        .route("/auth/register", post(controller::register))
        .route("/auth/login", post(controller::login))
        .route("/auth/logout", post(controller::logout))
        .route("/auth/me", get(controller::me))
        .route("/auth/forgot-password", post(controller::forgot))
        .route("/auth/reset-password", post(controller::reset))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn(private_response))
}
