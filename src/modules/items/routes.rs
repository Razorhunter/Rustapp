use super::controller as c;
use axum::{Router, routing::get};
use sqlx::PgPool;
pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/items", get(c::list).post(c::create))
        .route("/items/{id}", get(c::read).put(c::update).delete(c::remove))
}
