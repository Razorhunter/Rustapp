use super::{routes::private_response, security};
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    middleware,
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use sqlx::PgPool;

pub fn router() -> Router<PgPool> {
    Router::new()
        .route(
            "/login",
            get(|| async { Html(include_str!("../../../web/views/auth/login.html")) }),
        )
        .route(
            "/register",
            get(|| async { Html(include_str!("../../../web/views/auth/register.html")) }),
        )
        .route(
            "/forgot-password",
            get(|| async { Html(include_str!("../../../web/views/auth/forgot-password.html")) }),
        )
        .route(
            "/reset-password",
            get(|| async { Html(include_str!("../../../web/views/auth/reset-password.html")) }),
        )
        .route("/dashboard", get(dashboard))
        .layer(middleware::from_fn(private_response))
}
async fn dashboard(State(db): State<PgPool>, headers: HeaderMap) -> Response {
    match security::current_user(&db, &headers).await {
        Ok(_) => Html(include_str!("../../../web/views/auth/dashboard.html")).into_response(),
        Err(error) if error.0 == StatusCode::UNAUTHORIZED => Redirect::to("/login").into_response(),
        Err(error) => error.into_response(),
    }
}
