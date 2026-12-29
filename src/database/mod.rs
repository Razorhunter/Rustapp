//! PostgreSQL query builder. Use fixed names from application code, bind data separately.
mod reporting;
mod write;
pub use reporting::{Aggregate, Compare, Page};
use sea_query::{ColumnRef, IntoColumnRef, JoinType, extension::postgres::PgExpr};
use sqlx::{PgExecutor, Postgres, Transaction};
fn col(key: Name) -> ColumnRef {
    match key.split_once('.') {
        Some((t, "*")) => (Alias::new(t), Asterisk).into_column_ref(),
        Some((t, c)) => (Alias::new(t), Alias::new(c)).into_column_ref(),
        None if key == "*" => Asterisk.into_column_ref(),
        None => Alias::new(key).into_column_ref(),
    }
}

pub use sea_query::Order::{Asc, Desc};
pub use write::{Fields, Write};

use sea_query::{Alias, Asterisk, Expr, Order, PostgresQueryBuilder, Query, SimpleExpr, Value};
mod pg;
use sea_query::{ExprTrait, Values};
use sqlx::{Error, FromRow, PgPool, postgres::PgRow};

type Name = &'static str;
type Result<T> = std::result::Result<T, Error>;
type Bound = (String, Values);

pub struct DB;
impl DB {
    pub async fn begin_transaction(db: &PgPool) -> Result<Transaction<'static, Postgres>> {
        db.begin().await
    }
    /// Trusted, static SQL only. Bind all data through PostgreSQL placeholders.
    pub fn raw(sql: Name) -> sqlx::query::Query<'static, Postgres, sqlx::postgres::PgArguments> {
        sqlx::query(sql)
    }
    pub fn raw_as<T>(
        sql: Name,
    ) -> sqlx::query::QueryAs<'static, Postgres, T, sqlx::postgres::PgArguments>
    where
        T: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(sql)
    }

    pub fn table(name: Name) -> Builder {
        Builder {
            table: name,
            ..Builder::default()
        }
    }
}

#[derive(Default, Clone)]
#[must_use]
pub struct Builder {
    table: Name,
    columns: Option<Vec<Name>>,
    filters: Vec<SimpleExpr>,
    joins: Vec<(JoinType, Name, Name, Name)>,
    groups: Vec<Name>,
    projections: Vec<(SimpleExpr, Name)>,
    having: Vec<SimpleExpr>,
    orders: Vec<(Name, Order)>,
    limit: Option<u64>,
    offset: Option<u64>,
}

fn invalid(message: &str) -> Error {
    Error::Protocol(message.to_owned())
}

impl Builder {
    pub fn select<const N: usize>(mut self, names: [Name; N]) -> Self {
        self.columns = Some(names.into());
        self
    }
    fn filter(mut self, clause: SimpleExpr) -> Self {
        self.filters.push(clause);
        self
    }
    pub fn where_eq(self, key: Name, value: impl Into<Value>) -> Self {
        self.filter(Expr::col(col(key)).eq(value.into()))
    }
    pub fn where_gt(self, key: Name, value: impl Into<Value>) -> Self {
        self.filter(Expr::col(col(key)).gt(value.into()))
    }
    pub fn where_lt(self, key: Name, value: impl Into<Value>) -> Self {
        self.filter(Expr::col(col(key)).lt(value.into()))
    }
    pub fn where_null(self, key: Name) -> Self {
        self.filter(Expr::col(col(key)).is_null())
    }
    pub fn like(self, key: Name, pattern: impl Into<String>) -> Self {
        self.filter(Expr::col(col(key)).like(pattern.into()))
    }
    pub fn where_in<V: Into<Value>>(self, key: Name, values: impl IntoIterator<Item = V>) -> Self {
        let mut values = values.into_iter().peekable();
        if values.peek().is_none() {
            return self.filter(Expr::cust("FALSE"));
        }
        self.filter(Expr::col(col(key)).is_in(values.map(Into::into)))
    }
    pub fn where_between<V: Into<Value>>(self, key: Name, min: V, max: V) -> Self {
        self.filter(Expr::col(col(key)).between(min.into(), max.into()))
    }
    /// Combine the whole preceding condition with an alternative equality.
    pub fn or_where(mut self, key: Name, value: impl Into<Value>) -> Self {
        let next = Expr::col(col(key)).eq(value.into());
        let prior = self.filters.drain(..).reduce(SimpleExpr::and);
        self.filter(match prior {
            Some(p) => p.or(next),
            None => next,
        })
    }
    pub fn ilike(self, key: Name, pattern: impl Into<String>) -> Self {
        self.filter(Expr::col(col(key)).ilike(pattern.into()))
    }
    pub fn join(mut self, table: Name, left: Name, right: Name) -> Self {
        self.joins.push((JoinType::InnerJoin, table, left, right));
        self
    }
    pub fn left_join(mut self, table: Name, left: Name, right: Name) -> Self {
        self.joins.push((JoinType::LeftJoin, table, left, right));
        self
    }
    pub fn select_as(mut self, key: Name, alias: Name) -> Self {
        self.projections.push((Expr::col(col(key)), alias));
        self
    }
    pub fn order_by(mut self, key: Name, order: Order) -> Self {
        self.orders.push((key, order));
        self
    }
    pub fn limit(mut self, n: u64) -> Self {
        self.limit = Some(n);
        self
    }
    pub fn offset(mut self, n: u64) -> Self {
        self.offset = Some(n);
        self
    }

    fn build(self) -> Result<Bound> {
        let mut q = Query::select();
        match self.columns {
            Some(cols) if cols.is_empty() => return Err(invalid("Empty select list")),
            Some(cols) => q.columns(cols.into_iter().map(col)),
            None if !self.projections.is_empty() => &mut q,
            None if !self.groups.is_empty() => q.columns(self.groups.iter().copied().map(col)),
            None => q.column(Asterisk),
        };
        if self.limit.is_some_and(|n| n > i64::MAX as u64)
            || self.offset.is_some_and(|n| n > i64::MAX as u64)
        {
            return Err(invalid("Pagination overflow"));
        }
        for (expr, alias) in self.projections {
            q.expr_as(expr, Alias::new(alias));
        }
        q.from(Alias::new(self.table));
        for (kind, table, l, r) in self.joins {
            q.join(kind, Alias::new(table), Expr::col(col(l)).equals(col(r)));
        }
        for k in self.groups {
            q.group_by_col(col(k));
        }
        for h in self.having {
            q.and_having(h);
        }
        for clause in self.filters {
            q.and_where(clause);
        }
        for (k, d) in self.orders {
            q.order_by(col(k), d);
        }
        if let Some(n) = self.limit {
            q.limit(n);
        }
        if let Some(n) = self.offset {
            q.offset(n);
        }
        Ok(q.build(PostgresQueryBuilder))
    }
    pub async fn get<T>(self, db: impl PgExecutor<'_>) -> Result<Vec<T>>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let (sql, args) = pg::bind(self.build()?)?;
        sqlx::query_as_with(sql, args).fetch_all(db).await
    }
    /// Returns RowNotFound if no row matches, preserving the API's 404 response.
    pub async fn first<T>(mut self, db: impl PgExecutor<'_>) -> Result<T>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        self.limit = Some(std::cmp::min(self.limit.unwrap_or(1), 1));
        let (sql, args) = pg::bind(self.build()?)?;
        sqlx::query_as_with(sql, args).fetch_one(db).await
    }
}
#[cfg(test)]
mod tests;
