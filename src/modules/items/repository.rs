use super::model::{Input, Item};
use sqlx::PgPool;
use rust_app::{database::{DB, Desc, Fields}, fields,};

type Result<T> = std::result::Result<T, sqlx::Error>;
const COLUMNS: [&str; 4] = ["id", "sku", "name", "qty"];

fn data(i: Input) -> Fields {
    fields!["sku" => i.sku, "name" => i.name, "qty" => i.qty]
}

pub(super) async fn list(db: &PgPool) -> Result<Vec<Item>> {
    DB::table("items")
        .select(COLUMNS)
        .order_by("id", Desc)
        .get(db)
        .await
}

pub(super) async fn read(db: &PgPool, id: i64) -> Result<Item> {
    DB::table("items")
        .select(COLUMNS)
        .where_eq("id", id)
        .first(db)
        .await
}

pub(super) async fn create(db: &PgPool, i: Input) -> Result<Item> {
    DB::table("items").insert(data(i)).returning(db).await
}

pub(super) async fn update(db: &PgPool, id: i64, i: Input) -> Result<Item> {
    DB::table("items")
        .where_eq("id", id)
        .update(data(i))
        .returning(db)
        .await
}

pub(super) async fn remove(db: &PgPool, id: i64) -> Result<()> {
    let affected = DB::table("items")
        .where_eq("id", id)
        .delete()
        .execute(db)
        .await?;
    if affected == 0 {
        return Err(sqlx::Error::RowNotFound);
    }
    Ok(())
}
