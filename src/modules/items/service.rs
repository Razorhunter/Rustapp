use super::{
    model::{Input, Item},
    repository, validation,
};
use crate::error::AppError;
use sqlx::PgPool;

fn validated(i: Input) -> Result<Input, AppError> {
    let (sku, name) = validation::normalize(&i.sku, &i.name, i.qty).map_err(AppError::Invalid)?;
    Ok(Input {
        sku,
        name,
        qty: i.qty,
    })
}

fn write_error(e: sqlx::Error) -> AppError {
    if e.as_database_error()
        .is_some_and(|d| d.is_unique_violation())
    {
        return AppError::Conflict("SKU sudah digunakan.");
    }
    e.into()
}

pub(super) async fn list(db: &PgPool) -> Result<Vec<Item>, AppError> {
    Ok(repository::list(db).await?)
}

pub(super) async fn read(db: &PgPool, id: i64) -> Result<Item, AppError> {
    Ok(repository::read(db, id).await?)
}

pub(super) async fn create(db: &PgPool, i: Input) -> Result<Item, AppError> {
    repository::create(db, validated(i)?)
        .await
        .map_err(write_error)
}

pub(super) async fn update(db: &PgPool, id: i64, i: Input) -> Result<Item, AppError> {
    repository::update(db, id, validated(i)?)
        .await
        .map_err(write_error)
}

pub(super) async fn remove(db: &PgPool, id: i64) -> Result<(), AppError> {
    Ok(repository::remove(db, id).await?)
}
