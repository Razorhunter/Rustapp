mod health;
use crate::modules::items;
use axum::{Router, routing::get};
use sqlx::PgPool;
pub fn router(db: PgPool) -> Router {
    let api = Router::new()
        .route("/health", get(health::check))
        .merge(items::routes::router());
    Router::new().nest("/api", api).with_state(db)
}

#[cfg(test)]
mod tests;
