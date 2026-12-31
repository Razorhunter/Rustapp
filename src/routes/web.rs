use crate::modules::items;
use axum::{Router, http::StatusCode, response::Html};
use sqlx::PgPool;
use tower_http::services::{ServeDir, ServeFile};

pub fn router() -> Router<PgPool> {
    let web = Router::new().merge(items::web::router())
        .merge(crate::modules::auth::web::router());
    web.nest_service("/assets", ServeDir::new("web/public"))
        // Keep existing asset URLs working for the inventory page.
        .nest_service("/js", ServeDir::new("web/js"))
        .route_service("/style.css", ServeFile::new("web/public/style.css"))
        .route_service("/alpine.js", ServeFile::new("web/public/alpine.js"))
        .fallback(not_found)
}

async fn not_found() -> (StatusCode, Html<&'static str>) {
    (
        StatusCode::NOT_FOUND,
        Html(
            "<!doctype html><html lang=\"ms\"><meta charset=\"utf-8\"><title>404</title><h1>Halaman tidak ditemui.</h1><a href=\"/\">Halaman utama</a></html>",
        ),
    )
}
