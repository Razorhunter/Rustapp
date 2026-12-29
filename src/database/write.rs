use super::*;
use sea_query::OnConflict;
use sea_query::{DeleteStatement, InsertStatement, UpdateStatement};
use std::collections::HashSet;

pub type Fields = Vec<(Name, Value)>;

/// Build a heterogeneous list of column/value pairs.
#[macro_export]
macro_rules! fields {
    ($($key:literal => $value:expr),+ $(,)?) => {{
        let data: $crate::database::Fields = vec![$(($key,($value).into())),+];
        data
    }};
}

enum Action {
    Insert(Vec<Fields>, Option<(Vec<Name>, Vec<Name>)>),
    Update(Fields),
    Delete,
}
#[must_use]
pub struct Write {
    source: Builder,
    action: Action,
}

impl Builder {
    pub fn insert(self, data: Fields) -> Write {
        Write {
            source: self,
            action: Action::Insert(vec![data], None),
        }
    }
    pub fn insert_batch(self, rows: Vec<Fields>) -> Write {
        Write {
            source: self,
            action: Action::Insert(rows, None),
        }
    }
    pub fn upsert<const N: usize, const M: usize>(
        self,
        rows: Vec<Fields>,
        keys: [Name; N],
        updates: [Name; M],
    ) -> Write {
        Write {
            source: self,
            action: Action::Insert(rows, Some((keys.into(), updates.into()))),
        }
    }
    pub fn update(self, data: Fields) -> Write {
        Write {
            source: self,
            action: Action::Update(data),
        }
    }
    pub fn delete(self) -> Write {
        Write {
            source: self,
            action: Action::Delete,
        }
    }
}

impl Write {
    pub(super) fn build(self, return_row: bool) -> Result<Bound> {
        let b = self.source;
        if !b.joins.is_empty()
            || !b.groups.is_empty()
            || !b.having.is_empty()
            || !b.projections.is_empty()
            || b.columns.is_some()
            || !b.orders.is_empty()
            || b.limit.is_some()
            || b.offset.is_some()
        {
            return Err(invalid("Read clauses cannot be used for writes"));
        }
        let table = Alias::new(b.table);
        if !matches!(self.action, Action::Insert(..)) && b.filters.is_empty() {
            return Err(invalid("UPDATE and DELETE require WHERE"));
        }
        match self.action {
            Action::Insert(rows, conflict) => {
                let Some(first) = rows.first() else {
                    return Err(invalid("Empty batch"));
                };
                let names: Vec<_> = first.iter().map(|(k, _)| *k).collect();
                let unique: HashSet<_> = names.iter().copied().collect();
                if !b.filters.is_empty() || names.is_empty() || names.len() != unique.len() {
                    return Err(invalid("INSERT requires distinct fields and no WHERE"));
                }
                if rows.len() > 65535 / names.len() {
                    return Err(invalid("Batch exceeds PostgreSQL parameter limit"));
                }
                let mut q = InsertStatement::new();
                q.into_table(table)
                    .columns(names.iter().copied().map(Alias::new));
                for row in rows {
                    if row.iter().map(|(k, _)| *k).ne(names.iter().copied()) {
                        return Err(invalid(
                            "Batch rows must have identical columns in the same order",
                        ));
                    }
                    q.values(row.into_iter().map(|(_, v)| SimpleExpr::Value(v)))
                        .map_err(|e| invalid(&e.to_string()))?;
                }
                if let Some((keys, updates)) = conflict {
                    if keys.is_empty()
                        || updates.is_empty()
                        || keys.iter().chain(&updates).any(|k| !unique.contains(k))
                        || keys.iter().chain(&updates).collect::<HashSet<_>>().len()
                            != keys.len() + updates.len()
                    {
                        return Err(invalid(
                            "Use nonempty, distinct conflict and update columns present in the batch",
                        ));
                    }
                    q.on_conflict(
                        OnConflict::columns(keys.into_iter().map(Alias::new))
                            .update_columns(updates.into_iter().map(Alias::new))
                            .to_owned(),
                    );
                }
                if return_row {
                    q.returning_all();
                }
                Ok(q.build(PostgresQueryBuilder))
            }
            Action::Update(data) => {
                if data.is_empty() {
                    return Err(invalid("UPDATE needs fields"));
                }
                let mut q = UpdateStatement::new();
                q.table(table);
                for (key, value) in data {
                    q.value(Alias::new(key), value);
                }
                for clause in b.filters {
                    q.and_where(clause);
                }
                if return_row {
                    q.returning_all();
                }
                Ok(q.build(PostgresQueryBuilder))
            }
            Action::Delete => {
                let mut q = DeleteStatement::new();
                q.from_table(table);
                for clause in b.filters {
                    q.and_where(clause);
                }
                if return_row {
                    q.returning_all();
                }
                Ok(q.build(PostgresQueryBuilder))
            }
        }
    }
    /// Fetch one returned row. For UPDATE/DELETE use a unique filter, as all matches change.
    pub async fn returning<T>(self, db: impl PgExecutor<'_>) -> Result<T>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let (sql, args) = pg::bind(self.build(true)?)?;
        sqlx::query_as_with(sql, args).fetch_one(db).await
    }
    pub async fn returning_all<T>(self, db: impl PgExecutor<'_>) -> Result<Vec<T>>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let (sql, args) = pg::bind(self.build(true)?)?;
        sqlx::query_as_with(sql, args).fetch_all(db).await
    }
    pub async fn execute(self, db: impl PgExecutor<'_>) -> Result<u64> {
        let (sql, args) = pg::bind(self.build(false)?)?;
        Ok(sqlx::query_with(sql, args)
            .execute(db)
            .await?
            .rows_affected())
    }
}
