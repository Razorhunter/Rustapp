mod api;
mod health;
mod web;
use axum::{Router, routing::any};
use sqlx::PgPool;
pub fn router(db: PgPool) -> Router {
    Router::new()
        .nest("/api", api::router())
        .route("/api/", any(api::not_found))
        .merge(web::router())
        .with_state(db)
}

#[cfg(test)]
mod tests;
