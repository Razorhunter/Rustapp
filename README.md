# Vantara Kit

Demo tempatan tanpa login. Perlukan Docker Engine dan Compose v2, serta Internet untuk build pertama. Jalankan dari folder ini.

    docker compose up -d --build
    docker compose ps
    python3 tests/smoke.py

Buka http://127.0.0.1:8080 selepas API tersedia. Python 3 diperlukan untuk skrip ujian dan penjana modul sahaja. Ia mencipta satu SKU rawak, menyemak bacaan, konflik SKU dan kuantiti negatif, mengemas kini, kemudian memadam rekod ujian. Jika gagal, semak log.

    docker compose logs --tail=80 api1 api2 db web
    for i in 1 2 3 4; do curl -fsS http://127.0.0.1:8080/api/health; echo; done

NGINX menghidangkan fail statik Tailwind CSS dan Alpine.js serta mengagihkan /api/ secara round robin ke axum-1 dan axum-2. Health menguji sambungan DB dan memulangkan nama instance. Kedua-duanya menggunakan jadual PostgreSQL yang sama. Jika kedua-dua API dicipta semula dengan IP baharu, jalankan docker compose restart web untuk memuat semula alamat.

## API Routes

| Kaedah | Laluan | Respons berjaya |
|---|---|---|
| GET | /api/items | 200 senarai |
| GET | /api/items/1 | 200 item |
| POST | /api/items | 201 item baharu |
| PUT | /api/items/1 | 200 item terkini |
| DELETE | /api/items/1 | 204 tanpa kandungan |

Contoh POST dan PUT menggunakan JSON penuh.

    curl -i http://127.0.0.1:8080/api/items -H 'Content-Type: application/json' -d '{"sku":"CPU-01","name":"Pemproses","qty":7}'

SKU unik, 1–32 aksara ASCII huruf, angka, sengkang atau garis bawah. API menukarkan huruf kepada huruf besar. Nama 1–100 aksara. Kuantiti integer 0 hingga 2147483647. Ralat termasuk 400 untuk nilai tidak sah, 404 untuk ID tiada, 409 untuk SKU berulang dan 422 untuk jenis data JSON salah.

## DB::table() untuk PostgreSQL

Contoh lengkap ada di src/modules/items/repository.rs. API pembina query berada di src/database/mod.rs dan src/database/write.rs. SeaQuery membina SQL, manakala SQLx menjalankan query dengan nilai terikat.

    use vantara_kit::{database::{DB, Asc, Desc}, fields};

    let rows = DB::table("items")
        .select(["id", "sku", "name", "qty"])
        .where_gt("qty", 0)
        .like("name", "%SSD%")
        .order_by("name", Asc)
        .order_by("id", Desc)
        .limit(20).offset(0)
        .get::<Item>(db).await?;

    let row = DB::table("items").where_eq("id", id).first::<Item>(db).await?;

    let created = DB::table("items")
        .insert(fields!["sku" => "CPU-01", "name" => "CPU", "qty" => 2])
        .returning::<Item>(db).await?;

    let affected = DB::table("items")
        .where_eq("id", created.id)
        .update(fields!["qty" => 3])
        .execute(db).await?;

    let deleted = DB::table("items").where_eq("id", created.id)
        .delete().execute(db).await?;

- db ialah &PgPool. Item mesti melaksanakan sqlx::FromRow dan mempunyai semua medan yang diperlukan oleh hasil SELECT. Tanpa select(), semua kolum dipilih.
- Gunakan nama jadual dan kolum tetap. Petakan pilihan susunan pengguna kepada senarai nama dibenarkan. Syarat disambung dengan AND kecuali or_where. Dalam LIKE, % dan _ ialah wildcard.
- first() dan returning() memberi sqlx::Error::RowNotFound jika tiada rekod. execute() memberi bilangan rekod terjejas termasuk sifar.
- UPDATE dan DELETE tanpa syarat ditolak sebelum query dihantar. Semua rekod sepadan tetap diubah walaupun returning() membaca satu sahaja. Guna kunci unik untuk satu rekod. select, order_by, limit dan offset hanya untuk bacaan.
- Untuk JOIN, agregat, pagination, transaksi dan batch, rujuk [panduan lanjutan](QUERY_BUILDER.md).

## Panduan programmer

Setiap modul mengandungi satu fungsi aplikasi. Untuk menjejak POST /api/items, mula di src/routes/mod.rs yang memasang prefix /api, kemudian ikut fail dalam src/modules/items/.

| Fail | Tanggungjawab |
| --- | --- |
| routes.rs | Padankan kaedah dan laluan dengan controller |
| controller.rs | Ekstrak JSON, path dan pool, kemudian pilih kod HTTP |
| model.rs | Bentuk data Input dan Item |
| service.rs | Urus operasi, panggil validasi dan tafsir konflik SKU |
| validation.rs | Normalisasi dan semak nilai tanpa akses pangkalan data |
| repository.rs | DB::table() dan pemetaan rekod |

src/main.rs memulakan pool, migration dan server. src/config.rs membaca DATABASE_URL, POOL_SIZE dan BIND_ADDR daripada environment. src/error.rs mengubah ralat aplikasi kepada respons HTTP. Axum mengurus ralat pengekstrakan JSON dan path sendiri.

NGINX memetakan / dan /items melalui web/routes.conf kepada web/views/items/index.html. Edit HTML di situ, interaksi Alpine di web/js/items.js dan gaya global di web/css/app.css. web/default.conf mengandungi tetapan proxy. Browser membuat permintaan ke /api/items. Ambang stok rendah 1–5 hanya digunakan untuk paparan. Selepas perubahan frontend, jalankan docker compose up -d --build web.

## Contoh menambah modul pembekal

Jalankan dari root projek.

    python3 scripts/module.py suppliers

Penjana menulis fail baharu sahaja. Jika nama telah wujud ia berhenti. Daftar modul dengan tiga perubahan berikut.

1. Tambah baris ini dalam src/modules/mod.rs

       pub mod suppliers;

2. Dalam src/routes/mod.rs sambung rantai merge sebelum titik koma pada let api

       let api = Router::new()
           .route("/health", get(health::check))
           .merge(items::routes::router())
           .merge(crate::modules::suppliers::routes::router());

3. Tambah laluan dalam web/routes.conf

       location = /suppliers { try_files /views/suppliers/index.html =404; }

Jalankan docker compose up -d --build dan buka http://127.0.0.1:8080/suppliers. GET /api/suppliers mengembalikan [] sehingga repository disambungkan. Penjana tidak mencipta jadual atau CRUD penuh. Contoh sambungan berikut menganggap modul kedua ini ditambah selepas migration 001.

Buat migrations/002_suppliers.sql dengan kandungan berikut.

    CREATE TABLE suppliers (
        id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
        name VARCHAR(100) NOT NULL
    );

Dalam src/modules/suppliers/repository.rs tukar parameter _db kepada db dan ganti Ok(Vec::new()) dengan ungkapan ini.

    vantara_kit::database::DB::table("suppliers")
        .select(["id", "name"])
        .order_by("id", vantara_kit::database::Desc)
        .get(db)
        .await

Tambah kaedah tulis mengikut contoh items. Untuk projek baharu tanpa inventori, keluarkan pendaftaran items dan gantikan route halaman utama. Buang migration contoh hanya sebelum membina DB pertama. Bagi DB sedia ada tambah migration baharu.

## Ujian dan operasi

- cargo test --locked menjalankan ujian logik dan route tanpa pelayan DB. Dockerfile turut menjalankannya semasa build.
- python3 tests/smoke.py menguji API melalui NGINX dengan DB sebenar.
- docker compose down mengekalkan volume pgdata. Pilihan -v memadam data.
- Sebelum permulaan pertama, salin .env.example ke .env jika mahu menukar DB_PASSWORD. Gunakan nilai rawak alfanumerik. Compose membaca .env dan menghantar DATABASE_URL ke kedua-dua API.
- Ini demo tempatan tanpa login atau TLS. Jangan dedahkan terus ke Internet. Carian dibuat pada semua rekod dalam pelayar dan suntingan terakhir mengatasi perubahan terdahulu.
