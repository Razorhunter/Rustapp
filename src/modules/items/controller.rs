use super::{
    model::{Input, Item},
    service,
};
use crate::error::AppError;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use sqlx::PgPool;

pub(super) async fn list(State(db): State<PgPool>) -> Result<Json<Vec<Item>>, AppError> {
    Ok(Json(service::list(&db).await?))
}

pub(super) async fn read(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
) -> Result<Json<Item>, AppError> {
    Ok(Json(service::read(&db, id).await?))
}

pub(super) async fn create(
    State(db): State<PgPool>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Item>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(service::create(&db, input).await?),
    ))
}

pub(super) async fn update(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
    Json(input): Json<Input>,
) -> Result<Json<Item>, AppError> {
    Ok(Json(service::update(&db, id, input).await?))
}

pub(super) async fn remove(
    State(db): State<PgPool>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    service::remove(&db, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
