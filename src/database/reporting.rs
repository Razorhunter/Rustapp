use super::*;
use sea_query::Func;

#[derive(Debug, serde::Serialize)]
pub struct Page<T> {
    pub data: Vec<T>,
    pub total: i64,
    pub page: u32,
    pub per_page: u32,
    pub last_page: u64,
}
pub enum Aggregate {
    Count,
    Sum(Name),
    Avg(Name),
}
pub enum Compare {
    Eq,
    Gt,
    Gte,
    Lt,
    Lte,
}

impl Aggregate {
    fn expr(self) -> SimpleExpr {
        match self {
            Self::Count => Expr::col(Asterisk).count(),
            Self::Sum(k) => Expr::col(col(k)).sum(),
            Self::Avg(k) => Func::avg(Expr::col(col(k))).into(),
        }
    }
}
impl Builder {
    pub fn group_by(mut self, key: Name) -> Self {
        self.groups.push(key);
        self
    }
    pub fn aggregate(mut self, op: Aggregate, alias: Name) -> Self {
        self.projections.push((op.expr(), alias));
        self
    }
    pub fn having(mut self, op: Aggregate, cmp: Compare, value: impl Into<Value>) -> Self {
        let expr = Expr::expr(op.expr());
        let v = value.into();
        self.having.push(match cmp {
            Compare::Eq => expr.eq(v),
            Compare::Gt => expr.gt(v),
            Compare::Gte => expr.gte(v),
            Compare::Lt => expr.lt(v),
            Compare::Lte => expr.lte(v),
        });
        self
    }
    pub(super) fn count_query(mut self) -> Result<Bound> {
        self.limit = None;
        self.offset = None;
        self.orders.clear();
        let (sql, args) = self.build()?;
        Ok((format!("SELECT COUNT(*) FROM ({sql}) AS counted"), args))
    }
    pub async fn count(self, db: impl PgExecutor<'_>) -> Result<i64> {
        let (sql, args) = pg::bind(self.count_query()?)?;
        sqlx::query_scalar_with(sql, args).fetch_one(db).await
    }
    // PostgreSQL numeric can exceed f64 precision. Return the database's exact text.
    pub(super) fn scalar_query(mut self, op: Aggregate) -> Result<Bound> {
        if self.columns.is_some()
            || !self.groups.is_empty()
            || !self.projections.is_empty()
            || !self.having.is_empty()
            || self.limit.is_some()
            || self.offset.is_some()
        {
            return Err(invalid("Use aggregate() for grouped results"));
        }
        self.orders.clear();
        self.projections
            .push((op.expr().cast_as(Alias::new("text")), "value"));
        self.build()
    }
    pub async fn sum(self, key: Name, db: impl PgExecutor<'_>) -> Result<Option<String>> {
        let (sql, args) = pg::bind(self.scalar_query(Aggregate::Sum(key))?)?;
        sqlx::query_scalar_with(sql, args).fetch_one(db).await
    }
    pub async fn avg(self, key: Name, db: impl PgExecutor<'_>) -> Result<Option<String>> {
        let (sql, args) = pg::bind(self.scalar_query(Aggregate::Avg(key))?)?;
        sqlx::query_scalar_with(sql, args).fetch_one(db).await
    }
    pub(super) fn window(self, page: u32, per_page: u32) -> Result<Self> {
        if page == 0
            || !(1..=1000).contains(&per_page)
            || self.orders.is_empty()
            || self.limit.is_some()
            || self.offset.is_some()
        {
            return Err(invalid(
                "Require page >= 1, per_page 1..1000, ORDER BY and no prior limit or offset",
            ));
        }
        Ok(self
            .limit(per_page.into())
            .offset(u64::from(page - 1) * u64::from(per_page)))
    }
    pub async fn paginate<'a, T>(
        self,
        page: u32,
        per_page: u32,
        db: impl sqlx::Acquire<'a, Database = Postgres>,
    ) -> Result<Page<T>>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        let query = self.window(page, per_page)?;
        let mut conn = db.acquire().await?;
        let total = query.clone().count(&mut *conn).await?;
        let data = query.get(&mut *conn).await?;
        Ok(Page {
            data,
            total,
            page,
            per_page,
            last_page: (total as u64).div_ceil(per_page.into()),
        })
    }
}
