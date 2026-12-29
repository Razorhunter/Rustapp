//! PostgreSQL adapter for SeaQuery 1 and SQLx 0.9.
//! Only accepts internal builder output. Never pass user-supplied SQL here.
use super::{Bound, Result, Value, invalid};
use sqlx::{Arguments, AssertSqlSafe, Error, postgres::PgArguments};

pub(super) fn bind((sql, values): Bound) -> Result<(AssertSqlSafe<String>, PgArguments)> {
    let mut args = PgArguments::default();
    if values.0.len() > 65535 {
        return Err(invalid("Too many PostgreSQL parameters"));
    }
    for value in values.0 {
        match value {
            Value::Bool(v) => args.add(v),
            Value::TinyInt(v) => args.add(v.map(i16::from)),
            Value::SmallInt(v) => args.add(v),
            Value::Int(v) => args.add(v),
            Value::BigInt(v) => args.add(v),
            Value::TinyUnsigned(v) => args.add(v.map(i16::from)),
            Value::SmallUnsigned(v) => args.add(v.map(i32::from)),
            Value::Unsigned(v) => args.add(v.map(i64::from)),
            Value::BigUnsigned(v) => args.add(
                v.map(i64::try_from)
                    .transpose()
                    .map_err(|_| invalid("Value exceeds PostgreSQL bigint"))?,
            ),
            Value::Float(v) => args.add(v),
            Value::Double(v) => args.add(v),
            Value::String(v) => args.add(v),
            Value::Char(v) => args.add(v.map(|c| c.to_string())),
            Value::Bytes(v) => args.add(v),
            _ => return Err(invalid("Unsupported SeaQuery value type")),
        }
        .map_err(Error::Encode)?;
    }
    // SeaQuery quotes identifiers and emits placeholders. Values stay in args.
    Ok((AssertSqlSafe(sql), args))
}

#[cfg(test)]
mod tests {
    use super::bind;
    use crate::database::DB;
    use sqlx::Arguments;
    #[test]
    fn values_remain_separate() {
        let query = DB::table("items")
            .where_eq("name", "Ali's SSD")
            .where_between("qty", 0, 10)
            .limit(2)
            .build()
            .unwrap();
        let (text, args) = bind(query).unwrap();
        assert_eq!(args.len(), 4);
        assert!(text.0.contains("$4"));
        assert!(!text.0.contains("Ali"));
    }
    #[test]
    fn handles_nullable_values() {
        let query = DB::table("items")
            .insert(crate::fields!["sku"=>"CPU","name"=>Option::<String>::None,"qty"=>2])
            .build(true)
            .unwrap();
        assert_eq!(bind(query).unwrap().1.len(), 3);
    }
    #[test]
    fn oversized_integer_is_an_error() {
        let query = DB::table("items").where_eq("id", u64::MAX).build().unwrap();
        assert!(bind(query).is_err());
    }
}
