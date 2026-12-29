use super::{Aggregate, Asc, Builder, Compare, DB, Desc, Value};
use crate::fields;
#[test]
fn filters_bind_values() {
    let value = "O'Reilly";
    let (sql, args) = DB::table("items")
        .select(["id", "name"])
        .where_eq("name", value)
        .where_gt("qty", 0)
        .order_by("id", Desc)
        .limit(10)
        .offset(2)
        .build()
        .unwrap();
    assert_eq!(
        sql,
        r#"SELECT "id", "name" FROM "items" WHERE "name" = $1 AND "qty" > $2 ORDER BY "id" DESC LIMIT $3 OFFSET $4"#
    );
    assert!(!sql.contains(value));
    assert_eq!(args.0.len(), 4);
}
#[test]
fn no_unfiltered_writes() {
    assert!(DB::table("items").delete().build(false).is_err());
    assert!(
        DB::table("items")
            .update(fields!["qty"=>0])
            .build(true)
            .is_err()
    );
}
#[test]
fn reject_ignored_clauses() {
    assert!(
        DB::table("items")
            .where_eq("id", 1)
            .limit(1)
            .delete()
            .build(false)
            .is_err()
    );
    assert!(
        DB::table("items")
            .where_eq("id", 1)
            .insert(fields!["name"=>"Test"])
            .build(true)
            .is_err()
    );
    assert!(DB::table("items").insert(vec![]).build(false).is_err());
    assert!(DB::table("items").select([]).build().is_err());
}
#[test]
fn insert_returning() {
    let (sql, args) = DB::table("items")
        .insert(fields!["sku"=>"A","name"=>"SSD","qty"=>2])
        .build(true)
        .unwrap();
    assert_eq!(
        sql,
        r#"INSERT INTO "items" ("sku", "name", "qty") VALUES ($1, $2, $3) RETURNING *"#
    );
    assert_eq!(args.0.len(), 3);
}
#[test]
fn update_order() {
    let (sql, args) = DB::table("items")
        .where_eq("id", 12i64)
        .update(fields!["qty"=>5])
        .build(true)
        .unwrap();
    assert_eq!(
        sql,
        r#"UPDATE "items" SET "qty" = $1 WHERE "id" = $2 RETURNING *"#
    );
    assert_eq!(args.0, vec![Value::from(5), Value::from(12i64)]);
}
#[test]
fn delete_filtered() {
    let (sql, _) = DB::table("items")
        .where_eq("id", 7i64)
        .delete()
        .build(false)
        .unwrap();
    assert_eq!(sql, r#"DELETE FROM "items" WHERE "id" = $1"#);
}

fn report() -> Builder {
    DB::table("items")
        .left_join("vendors", "items.id", "vendors.item_id")
        .select(["items.sku"])
        .aggregate(Aggregate::Count, "matches")
        .group_by("items.sku")
        .having(Aggregate::Count, Compare::Gte, 1i64)
        .order_by("items.sku", Asc)
}

#[test]
fn complex_filters() {
    let (sql, values) = DB::table("items")
        .where_in("id", [1i64, 2])
        .where_between("qty", 0, 10)
        .or_where("sku", "A")
        .ilike("name", "%SSD%")
        .build()
        .unwrap();
    assert!(
        sql.contains("IN ($1, $2)")
            && sql.contains("BETWEEN $3 AND $4")
            && sql.contains(" OR ")
            && sql.contains("ILIKE $6"),
        "{sql}"
    );
    assert_eq!(values.0.len(), 6);
    assert!(!sql.contains("SSD"));
    assert!(
        DB::table("items")
            .where_in("id", Vec::<i64>::new())
            .build()
            .unwrap()
            .0
            .contains("WHERE FALSE")
    );
}
#[test]
fn grouped_join_and_count() {
    let (sql, _) = report().limit(5).count_query().unwrap();
    for s in [
        "LEFT JOIN",
        r#""items"."id" = "vendors"."item_id""#,
        "GROUP BY",
        "HAVING COUNT(*) >= $1",
        "SELECT COUNT(*) FROM (",
    ] {
        assert!(sql.contains(s), "{sql}");
    }
    assert!(!sql.contains("LIMIT") && !sql.contains("ORDER BY"));
    let (sql, _) = DB::table("items")
        .join("vendors", "items.id", "vendors.item_id")
        .select_as("vendors.name", "vendor")
        .build()
        .unwrap();
    assert!(sql.contains(r#""vendors"."name" AS "vendor""#) && sql.contains("INNER JOIN"));
}
#[test]
fn pagination_guards() {
    assert!(report().window(0, 5).is_err());
    assert!(report().window(1, 1001).is_err());
    assert!(DB::table("items").window(1, 10).is_err());
    assert!(report().offset(3).window(1, 2).is_err());
    let (_, values) = report().window(3, 5).unwrap().build().unwrap();
    assert_eq!(values.0, vec![1i64.into(), 5u64.into(), 10u64.into()]);
}
#[test]
fn batch_validation() {
    let row = fields!["sku"=>"B","qty"=>7];
    assert!(
        DB::table("items")
            .insert_batch(vec![])
            .build(false)
            .is_err()
    );
    assert!(
        DB::table("items")
            .insert_batch(vec![row.clone(), fields!["qty"=>2,"sku"=>"A"]])
            .build(false)
            .is_err()
    );
    assert!(
        DB::table("items")
            .upsert(vec![row.clone()], ["id"], ["qty"])
            .build(false)
            .is_err()
    );
    let (sql, args) = DB::table("items")
        .upsert(vec![row, fields!["sku"=>"A","qty"=>1]], ["sku"], ["qty"])
        .build(true)
        .unwrap();
    assert!(
        sql.contains("ON CONFLICT") && sql.contains("DO UPDATE") && sql.contains("RETURNING"),
        "{sql}"
    );
    assert_eq!(args.0.len(), 4);
}
#[test]
fn no_ignored_write_filters() {
    assert!(report().where_eq("id", 3).delete().build(false).is_err());
    assert!(
        DB::table("items")
            .select_as("name", "n")
            .where_eq("id", 3)
            .update(fields!["qty"=>1])
            .build(false)
            .is_err()
    );
    assert!(
        DB::table("items")
            .group_by("qty")
            .where_eq("id", 3)
            .delete()
            .build(false)
            .is_err()
    );
}
#[test]
fn scalar_precision() {
    for op in [Aggregate::Sum("qty"), Aggregate::Avg("qty")] {
        let (sql, _) = DB::table("items").scalar_query(op).unwrap();
        assert!(sql.contains("AS text"), "{sql}");
    }
    assert!(report().scalar_query(Aggregate::Sum("qty")).is_err());
}
