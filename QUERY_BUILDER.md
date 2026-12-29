# DB Query Builder • Fasa 2–5

Semua contoh menggunakan db jenis &PgPool dalam fungsi async yang memulangkan Result. Import yang diperlukan bergantung pada query.

```rust
use vantara_kit::{database::{DB, Asc, Desc, Aggregate, Compare}, fields};
```

## Fasa 2 • Carian dan penapis

```rust
let data = DB::table("items")
    .where_in("sku", ["SSD-02", "KB-05"])
    .where_between("qty", 1, 5)
    .or_where("sku", "NET-01")
    .ilike("name", "%a%")
    .order_by("id", Desc)
    .get::<Item>(db).await?;
```

or_where bermaksud (semua syarat sebelumnya OR kolum = nilai). Penapis selepas itu menggunakan AND pada keseluruhan kumpulan. Letak syarat wajib seperti tenant_id selepas kumpulan OR. where_between termasuk kedua-dua had. where_in dengan senarai kosong menghasilkan FALSE. ILIKE mengabaikan perbezaan huruf besar dan kecil. % dan _ berfungsi sebagai wildcard.

## Fasa 3 • JOIN, GROUP BY dan HAVING

Contoh berikut mengandaikan jadual stock_moves(item_id bigint, qty integer). Migration demo asal kekal. Untuk contoh yang menggunakan jadual sementara, lihat tests/postgres.rs.

```rust
let rows = DB::table("items")
    .join("stock_moves", "items.id", "stock_moves.item_id")
    .select(["items.sku"])
    .aggregate(Aggregate::Sum("stock_moves.qty"), "units")
    .group_by("items.sku")
    .having(Aggregate::Sum("stock_moves.qty"), Compare::Gte, 10i64)
    .order_by("items.sku", Asc)
    .get::<(String, i64)>(db).await?;
```

join dan left_join menggunakan syarat sama dengan. Gunakan select_as("items.name", "item_name") untuk alias. Panggil group_by berkali-kali untuk beberapa kolum. Compare menyokong Eq, Gt, Gte, Lt dan Lte. Aggregate::Count mengira COUNT(*) termasuk baris LEFT JOIN yang tiada padanan. Agregat berkumpulan mengekalkan jenis asal PostgreSQL. SUM(integer) ialah bigint dan AVG(integer) ialah numeric. Untuk numeric gunakan jenis SQLx yang menyokong decimal atau raw_as dengan cast kepada text. Untuk hasil nullable gunakan Option.

## Fasa 4 • Statistik dan pagination

```rust
let q = DB::table("items").where_gt("qty", 0);
let total = q.clone().count(db).await?;
let sum = q.clone().sum("qty", db).await?;
let avg = q.clone().avg("qty", db).await?;
let page = q.order_by("id", Desc).paginate::<Item>(1, 20, db).await?;
```

count memulangkan i64 dan mengira bilangan kumpulan jika ada GROUP BY. Ia mengabaikan limit dan offset. sum dan avg untuk satu nilai memulangkan Option<String> supaya ketepatan angka PostgreSQL dikekalkan. None bermaksud tiada nilai bukan NULL. Untuk laporan kumpulan guna aggregate.

Page mengandungi data, total, page, per_page dan last_page. Nombor halaman bermula pada 1. per_page ialah 1 hingga 1000. last_page ialah 0 jika kosong. Gunakan susunan yang unik seperti id. Jangan gabung dengan limit atau offset manual. Dua query dijalankan pada sambungan sama. Jika perlukan snapshot konsisten semasa penulisan serentak, gunakan transaksi REPEATABLE READ sebelum query pertama.

## Fasa 5 • Transaksi, batch, upsert dan SQL

```rust
let mut tx = DB::begin_transaction(db).await?;
let rows = vec![
    fields!["sku" => "P-01", "name" => "CPU", "qty" => 3],
    fields!["sku" => "P-02", "name" => "RAM", "qty" => 6],
];
let changed = DB::table("items")
    .upsert(rows, ["sku"], ["name", "qty"])
    .execute(&mut *tx).await?;
if changed == 2 {
    tx.commit().await?;
} else {
    tx.rollback().await?;
}
```

Hantar &mut *tx kepada setiap operasi dalam transaksi. Jika fungsi keluar melalui ? sebelum commit, SQLx mengurus rollback apabila transaksi dilepaskan. Untuk sisipan biasa, guna insert_batch(rows).returning_all::<Item>(db).await? atau execute(db). Setiap baris mesti mempunyai kolum yang sama mengikut susunan sama. Pecahkan batch besar supaya jumlah parameter setiap statement tidak melebihi 65,535. Kunci konflik upsert memerlukan kekangan unik yang sepadan. Jangan ulang kunci konflik dalam batch yang sama.

```rust
let rows = DB::raw_as::<Item>(
    "SELECT id, sku, name, qty FROM items WHERE qty >= $1"
).bind(2i32).fetch_all(db).await?;

let result = DB::raw("UPDATE items SET qty = $1 WHERE sku = $2")
    .bind(5i32).bind("P-01").execute(db).await?;
```

SQL mentah hanya menerima teks statik. Bind semua nilai dengan .bind(). Semakan WHERE dalam wrapper tidak terpakai kepada SQL mentah. Nama jadual dan kolum builder mesti datang daripada kod aplikasi.

## Jalankan ujian

- cargo test --locked untuk ujian unit tanpa sambungan DB.
- docker compose --profile test run --build --rm db-test untuk ujian SQLx pada PostgreSQL Compose. Ujian menggunakan jadual sementara dengan satu sambungan.
- Jika PostgreSQL sudah tersedia dan TEST_DATABASE_URL telah ditetapkan, gunakan cargo test --locked --test postgres -- --ignored.
- Selepas docker compose up -d --build, jalankan python3 tests/smoke.py untuk menyemak API inventori. Paparan asal masih menggunakan carian dalam pelayar. Fungsi baharu tersedia di lapisan database.
