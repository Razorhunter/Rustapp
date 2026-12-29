//! Requires a database connection with permission to create temporary tables.
use sqlx::postgres::PgPoolOptions;
use rust_app::{
    database::{Aggregate, Asc, Compare, DB},
    fields,
};

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL"]
async fn round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect(&std::env::var("TEST_DATABASE_URL")?)
        .await?;
    let mut tx = DB::begin_transaction(&db).await?;
    DB::raw("CREATE TEMP TABLE kit_test (sku text PRIMARY KEY, qty int NOT NULL)")
        .execute(&mut *tx)
        .await?;
    DB::raw("CREATE TEMP TABLE kit_tags (sku text, label text)")
        .execute(&mut *tx)
        .await?;
    DB::raw("INSERT INTO kit_tags VALUES ($1,$2)")
        .bind("A")
        .bind("IT")
        .execute(&mut *tx)
        .await?;
    let t = || DB::table("kit_test");
    let rows = t()
        .insert_batch(vec![
            fields!["sku"=>"A","qty"=>1],
            fields!["sku"=>"B","qty"=>2],
        ])
        .returning_all::<(String, i32)>(&mut *tx)
        .await?;
    assert_eq!(rows.len(), 2);
    t().upsert(vec![fields!["sku"=>"A","qty"=>3]], ["sku"], ["qty"])
        .execute(&mut *tx)
        .await?;
    let page = t()
        .where_between("qty", 2, 3)
        .order_by("sku", Asc)
        .paginate::<(String, i32)>(2, 1, &mut *tx)
        .await?;
    assert_eq!(
        (page.total, page.last_page, page.data),
        (2, 2, vec![("B".into(), 2)])
    );
    assert_eq!(
        t().where_in("sku", ["A", "C"])
            .or_where("qty", 2)
            .ilike("sku", "a%")
            .count(&mut *tx)
            .await?,
        1
    );
    assert_eq!(
        t().where_in("sku", Vec::<String>::new())
            .delete()
            .execute(&mut *tx)
            .await?,
        0
    );
    assert_eq!(t().sum("qty", &mut *tx).await?.as_deref(), Some("5"));
    assert_eq!(
        t().avg("qty", &mut *tx).await?.unwrap().parse::<f64>()?,
        2.5
    );
    let report = t()
        .left_join("kit_tags", "kit_test.sku", "kit_tags.sku")
        .select(["kit_test.sku"])
        .aggregate(Aggregate::Count, "n")
        .group_by("kit_test.sku")
        .having(Aggregate::Count, Compare::Gt, 0i64);
    assert_eq!(report.count(&mut *tx).await?, 2);
    assert_eq!(
        t().join("kit_tags", "kit_test.sku", "kit_tags.sku")
            .count(&mut *tx)
            .await?,
        1
    );
    tx.commit().await?;
    let mut tx = DB::begin_transaction(&db).await?;
    t().where_eq("sku", "A").delete().execute(&mut *tx).await?;
    tx.rollback().await?;
    let result = DB::raw_as::<(i32,)>("SELECT qty FROM kit_test WHERE sku=$1")
        .bind("A")
        .fetch_one(&db)
        .await?;
    assert_eq!(result, (3,));
    db.close().await;
    Ok(())
}
