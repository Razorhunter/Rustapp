use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use sqlx::PgPool;
use tower::ServiceExt;

async fn response(method: &str, path: &str) -> axum::response::Response {
    let pool = PgPool::connect_lazy("postgres://localhost/stok").unwrap();
    super::router(pool)
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn web_pages_and_head_work_without_database() {
    for path in ["/", "/items"] {
        let page = response("GET", path).await;
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()["content-type"], "text/html; charset=utf-8");
        let body = axum::body::to_bytes(page.into_body(), 100_000)
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&body).contains("Inventori"));
        let head = response("HEAD", path).await;
        assert_eq!(head.status(), StatusCode::OK);
        assert!(
            axum::body::to_bytes(head.into_body(), 100_000)
                .await
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(
        response("POST", "/items").await.status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[tokio::test]
async fn web_and_api_have_separate_not_found_responses() {
    for path in ["/api", "/api/", "/api/not-found"] {
        let api = response("GET", path).await;
        assert_eq!(api.status(), StatusCode::NOT_FOUND, "{path}");
        assert_eq!(api.headers()["content-type"], "application/json", "{path}");
    }
    let web = response("GET", "/not-found").await;
    assert_eq!(web.status(), StatusCode::NOT_FOUND);
    assert_eq!(web.headers()["content-type"], "text/html; charset=utf-8");
}

#[tokio::test]
async fn assets_are_served_without_exposing_project_files() {
    let js = response("GET", "/js/items.js").await;
    assert_eq!(js.status(), StatusCode::OK);
    let body = axum::body::to_bytes(js.into_body(), 100_000).await.unwrap();
    assert!(String::from_utf8_lossy(&body).contains("inventory"));
    for path in [
        "/.env",
        "/Cargo.toml",
        "/views/items/index.html",
        "/js/../Cargo.toml",
        "/js/%2e%2e/Cargo.toml",
        "/assets/../Cargo.toml",
        "/assets/missing.css",
    ] {
        assert_eq!(
            response("GET", path).await.status(),
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
}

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

#[tokio::test]
async fn auth_pages_and_guest_dashboard() {
    for path in ["/login", "/register", "/forgot-password", "/reset-password"] {
        let page = response("GET", path).await;
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()["cache-control"], "no-store");
        assert_eq!(page.headers()["referrer-policy"], "no-referrer");
    }
    let dashboard = response("GET", "/dashboard").await;
    assert_eq!(dashboard.status(), StatusCode::SEE_OTHER);
    assert_eq!(dashboard.headers()["location"], "/login");
    assert_eq!(
        response("GET", "/api/auth/me").await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn auth_rejects_writes_without_csrf_header() {
    for (path, body) in [
        ("login", r#"{"email":"a@example.com","password":"test"}"#),
        (
            "register",
            r#"{"name":"A","email":"a@example.com","password":"test","password_confirmation":"test"}"#,
        ),
        ("forgot-password", r#"{"email":"a@example.com"}"#),
        (
            "reset-password",
            r#"{"token":"test","password":"test","password_confirmation":"test"}"#,
        ),
        ("logout", "{}"),
    ] {
        assert_eq!(
            status("POST", &format!("/api/auth/{path}"), body).await,
            StatusCode::FORBIDDEN
        );
    }
}
