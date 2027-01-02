# Rustapp — Web + API

Aplikasi contoh dengan modul auth default (login, register dan reset kata laluan). Perlukan Docker Engine, Compose v2 dan Python 3.11+ untuk CLI, serta Internet untuk build pertama. Jalankan dari folder ini.

    ./rustapp up
    docker compose ps
    python3 tests/smoke.py

Buka http://127.0.0.1:8080 selepas API tersedia. Smoke test mencipta satu SKU rawak, menyemak bacaan, konflik SKU dan kuantiti negatif, mengemas kini, kemudian memadam rekod ujian. Jika gagal, semak log.

    ./rustapp logs --tail 80
    for i in 1 2 3 4; do curl -fsS http://127.0.0.1:8080/api/health; echo; done

Axum menghidangkan halaman HTML, aset Tailwind CSS/Alpine.js dan API JSON daripada aplikasi yang sama. NGINX mengagihkan semua permintaan secara round robin ke axum-1 dan axum-2. Health menguji sambungan DB dan memulangkan nama instance. Kedua-duanya menggunakan jadual PostgreSQL yang sama. Compose menunggu kedua-dua API sihat sebelum memulakan NGINX. Resolver Docker membolehkan NGINX memuat semula alamat API apabila container dicipta semula (memerlukan NGINX 1.27.3+).

## Login, register dan lupa kata laluan

Buka [Register](http://127.0.0.1:8080/register), [Login](http://127.0.0.1:8080/login) atau [Lupa kata laluan](http://127.0.0.1:8080/forgot-password). Selepas login, pengguna masuk ke `/dashboard`. Untuk local, e-mel reset boleh dibaca dalam [Mailpit](http://127.0.0.1:8025). Tiada akaun default; daftar akaun sendiri.

Panduan [Bearer token untuk mobile dan Postman](AUTH.md#api-bearer-mobile-postman-cli), SMTP, sesi dan cara melindungi handler ada dalam [AUTH.md](AUTH.md). Inventori dan modul hasil generator masih public sehingga dipasang guard auth.

## API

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

    use rust_app::{database::{DB, Asc, Desc}, fields};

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

Setiap modul mengandungi satu fungsi aplikasi. Untuk menjejak POST /api/items, mula di src/routes/mod.rs yang memasang prefix /api pada src/routes/api.rs, kemudian ikut fail dalam src/modules/items/.

| Fail | Tanggungjawab |
| --- | --- |
| routes.rs | Padankan kaedah dan laluan API dengan controller |
| web.rs | Route dan controller halaman HTML |
| controller.rs | Ekstrak JSON, path dan pool, kemudian pilih kod HTTP |
| model.rs | Bentuk data Input dan Item |
| service.rs | Urus operasi, panggil validasi dan tafsir konflik SKU |
| validation.rs | Normalisasi dan semak nilai tanpa akses pangkalan data |
| repository.rs | DB::table() dan pemetaan rekod |

src/main.rs memulakan pool, migration dan server. src/config.rs membaca DATABASE_URL, POOL_SIZE dan BIND_ADDR daripada environment. src/error.rs mengubah ralat aplikasi kepada respons HTTP. Axum mengurus ralat pengekstrakan JSON dan path sendiri.

## Route web dan API

Kedua-duanya berjalan dalam satu proses Axum pada port 8000. Compose menyediakan dua instance di belakang NGINX pada http://127.0.0.1:8080.

| Laluan | Pengendali | Kandungan |
| --- | --- | --- |
| `/`, `/items` | `src/modules/items/web.rs` | HTML inventori |
| `/api/items`, `/api/items/{id}` | `src/modules/items/controller.rs` | CRUD JSON |
| `/api/health` | `src/routes/health.rs` | Status DB dan nama instance |
| `/assets/*` | `web/public/` | Aset hasil build |
| `/js/*` | `web/js/` | JavaScript aplikasi |
| `/style.css`, `/alpine.js` | Fail dalam `web/public/` | URL aset sedia ada |

Daftar router web dalam `src/routes/web.rs` dan router API dalam `src/routes/api.rs`. Prefix `/api` dipasang sekali dalam `src/routes/mod.rs`. Route web boleh menerima `State<PgPool>`, `Path` atau `Query` seperti controller API dan berkongsi service/repository modul. Controller web memulangkan `Html`, controller API memulangkan `Json`.

View `web/views/items/index.html` dimasukkan dalam binary melalui `include_str!`; bina semula Rust selepas mengubah HTML. Edit interaksi inventori di `web/js/items.js` dan gaya di `web/css/app.css`. Dalam mod biasa, jalankan `./rustapp up` selepas perubahan. Mod development di bawah mengurus build dan browser reload secara automatik. NGINX tidak memerlukan pendaftaran route baharu.

Route web yang tiada memberi HTML 404; endpoint `/api` yang tiada memberi JSON 404. Ralat CRUD sedia ada kekal menggunakan status HTTP dan mesej teks. Fail projek, view mentah dan konfigurasi tidak didedahkan sebagai direktori statik.

## Menjana modul

    ./rustapp make:module suppliers --fields name:string,active:bool --dry-run
    ./rustapp make:module suppliers --fields name:string,active:bool

Tanpa flag `--web`/`--api`, CLI menjana CRUD API `/api/suppliers`, halaman senarai `/suppliers`, migration dan pendaftaran kedua-dua router. Halaman yang dijana membaca data daripada API; borang tambah/edit/padam perlu dibina mengikut keperluan modul. Inventori sedia ada mempunyai UI CRUD penuh.

    ./rustapp make:module products --api --fields name:string,qty:int
    ./rustapp make:module about --web

`api` menjana CRUD dan migration sahaja. `web` menjana halaman HTML dan controller sahaja tanpa jadual atau API. `--no-migration` boleh digunakan dalam mod `api`/`both` untuk jadual sedia ada yang sepadan. Semak migration sebelum startup kerana SQLx menjalankannya secara automatik. `scripts/module.py` kini menghantar arahan ke CLI yang sama.

Rujuk [panduan CLI](RUSTAPP-CLI.md). Untuk projek baharu tanpa inventori, keluarkan pendaftaran items daripada kedua-dua router dan gantikan route halaman utama. Buang migration contoh hanya sebelum membina DB pertama; bagi DB sedia ada, tambah migration baharu.

## Development: save dan auto reload

Jalankan sekali dari root projek:

    ./rustapp serve
    ./rustapp logs -f app

Buka **http://127.0.0.1:8080/items**. Jika tab sudah terbuka dari mod biasa, refresh sekali untuk memuatkan sambungan live reload. Build pertama memuat turun dependency dan compile Rust; halaman menunggu akan refresh sendiri sehingga app sedia.

| Perubahan selepas save | Tindakan automatik |
| --- | --- |
| `src/**/*.rs`, `web/views/**/*.html` | Compile incremental, restart app, reload browser apabila health check berjaya |
| `web/js/**/*.js` | Reload browser |
| `web/css/app.css`, kelas Tailwind dalam HTML/JS | Bina CSS semula dan reload browser |
| Migration baharu | Compile, restart dan jalankan migration seperti startup biasa |
| `Cargo.toml`, `Cargo.lock` | Compile semula menggunakan lockfile |

Tidak perlu rebuild imej Docker setiap kali save. Perubahan Rust/HTML tetap memerlukan masa compile, biasanya lebih pantas selepas build pertama kerana cache Cargo disimpan dalam volume. Jika compile gagal, app terakhir yang berjaya terus berjalan; betulkan error dalam log dan save lagi. Jika build berjaya tetapi startup gagal, semak error DB/migration dalam log.

Mod ini menggunakan satu app di belakang BrowserSync. Ia menggantikan container API/NGINX mod biasa melalui `--remove-orphans` dan menggunakan **volume PostgreSQL projek yang sama**, jadi data dan migration dikongsi. Bind mount kod adalah read-only di dalam container; cache build, npm dan aset dijana dalam volume development. Polling watcher menyokong folder bind mount Docker. Browser melakukan full-page reload, jadi input borang yang belum disimpan boleh hilang.

Selepas menambah dependency Rust, kemas kini `Cargo.lock` di host (contohnya `cargo check`). Untuk dependency npm, kemas kini `web/package.json`/`web/package-lock.json`, kemudian restart app supaya `npm ci` dijalankan semula. Perubahan skrip `web/dev.mjs` atau `web/build.mjs` juga memerlukan restart:

    docker compose -f compose.dev.yaml restart app

Jika mengubah `.env`, Compose atau Dockerfile development, ulang `./rustapp serve`. Untuk kembali kepada mod biasa:

    ./rustapp up

Live reload hanya aktif dalam mod development. Smoke test yang sama boleh digunakan: `python3 tests/smoke.py`.

Ujian khusus live reload: `node tests/dev_reload.mjs` (Node 22+ di host). Ia mengubah sementara HTML/JS/CSS/Rust, menguji signal reload serta pemulihan selepas compile gagal, kemudian memulihkan fail. Jangan sunting fail tersebut serentak semasa ujian berjalan.

## Jalankan tanpa NGINX

Dengan PostgreSQL tersedia, bina aset dan jalankan dari root projek:

    npm ci --prefix web
    npm run build --prefix web
    DATABASE_URL=postgres://USER:PASSWORD@127.0.0.1:5432/DATABASE BIND_ADDR=127.0.0.1:8000 cargo run --locked --bin app

Buka http://127.0.0.1:8000/items dan http://127.0.0.1:8000/api/items. Node diperlukan untuk bina aset sahaja; runtime Rust tidak memerlukan Node atau NGINX. `.env` dibaca oleh Compose, bukan secara automatik oleh `cargo run`. Direktori kerja runtime mesti root projek (Docker menggunakan `/app`) supaya `web/public` dan `web/js` ditemui.

## Ujian dan operasi

CLI membungkus operasi Docker supaya Rust tidak wajib dipasang pada host:

    ./rustapp build
    ./rustapp clean
    ./rustapp check
    ./rustapp test
    ./rustapp fmt --check
    ./rustapp clippy
    ./rustapp migrate
    ./rustapp shell
    ./rustapp down

`fmt` tanpa `--check` memformat kod host. `build --release` menghasilkan binary optimized dalam volume cache development. `migrate` menjalankan migration dan keluar tanpa membuka server. `shell` memerlukan container development aktif. `down` mengekalkan database dan cache. Pilihan lanjut dan perbezaan mod ada dalam [panduan CLI](RUSTAPP-CLI.md).

Jika API berulang kali restart dengan `VersionMissing(N)`, DB sudah mempunyai migration versi N tetapi failnya tiada dalam binary. Pulihkan fail migration asal yang sepadan dengan checksum DB, kemudian jalankan `docker compose up -d --build --wait`. Jangan padam atau ubah migration yang telah dijalankan; buat migration baharu untuk perubahan schema. Menjalankan `docker compose up` tanpa build tidak memasukkan perubahan migration atau kod ke dalam binary.

- `./rustapp test` menjalankan ujian logik dan route tanpa pelayan DB. Dockerfile turut menjalankannya semasa build.
- `python3 tests/test_cli.py` menguji generator dalam direktori sementara.
- `python3 tests/test_commands.py` menguji wrapper command dengan Docker palsu, termasuk pemilihan mod, argumen dan kod keluar.
- `RUSTAPP_CHECK_GENERATED=1 python3 tests/test_cli.py` turut compile dan menguji route modul hasil penjanaan.
- `python3 tests/smoke.py` menguji halaman, aset dan CRUD API melalui NGINX dengan DB sebenar. Guna `--base-url http://127.0.0.1:8000` untuk server Axum terus.
- docker compose down mengekalkan volume pgdata. Pilihan -v memadam data.
- Sebelum permulaan pertama, salin .env.example ke .env jika mahu menukar DB_PASSWORD. Gunakan nilai rawak alfanumerik. Compose membaca .env dan menghantar DATABASE_URL ke kedua-dua API.
- Ini demo tempatan; inventori masih public dan TLS belum dikonfigurasi. Jangan dedahkan terus ke Internet. Carian dibuat pada semua rekod dalam pelayar dan suntingan terakhir mengatasi perubahan terdahulu.
