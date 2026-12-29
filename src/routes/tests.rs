use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use sqlx::PgPool;
use tower::ServiceExt;

async fn status(method: &str, path: &str, payload: &'static str) -> StatusCode {
    let pool = PgPool::connect_lazy("postgres://localhost/stok").unwrap();
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("Content-Type", "application/json")
        .body(Body::from(payload))
        .unwrap();
    super::router(pool).oneshot(request).await.unwrap().status()
}

#[tokio::test]
async fn invalid_create_and_update() {
    let bad = r#"{"sku":"BAD SKU","name":"CPU","qty":1}"#;
    assert_eq!(
        status("POST", "/api/items", bad).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        status("PUT", "/api/items/1", bad).await,
        StatusCode::BAD_REQUEST
    );
}
#[tokio::test]
async fn requires_quantity() {
    assert_eq!(
        status("POST", "/api/items", r#"{"sku":"CPU","name":"CPU"}"#).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}
#[tokio::test]
async fn rejects_wrong_method() {
    assert_eq!(
        status("DELETE", "/api/items", "").await,
        StatusCode::METHOD_NOT_ALLOWED
    );
}
