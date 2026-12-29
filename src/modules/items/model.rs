use serde::{Deserialize, Serialize};
#[derive(Serialize, sqlx::FromRow)]
pub(super) struct Item {
    pub(super) id: i64,
    pub(super) sku: String,
    pub(super) name: String,
    pub(super) qty: i32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    pub(super) sku: String,
    pub(super) name: String,
    pub(super) qty: i32,
}
