use axum::{Router, response::Html, routing::get};
use sqlx::PgPool;

pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/", get(index))
        .route("/items", get(index))
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../../../web/views/items/index.html"))
}
