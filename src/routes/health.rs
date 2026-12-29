use crate::error::AppError;
use axum::extract::State;
use sqlx::PgPool;
pub(super) async fn check(State(db): State<PgPool>) -> Result<String, AppError> {
    sqlx::query("SELECT 1").execute(&db).await?;
    Ok(std::env::var("HOSTNAME").unwrap_or_else(|_| "local".into()))
}
