# Rustapp CLI — Web + API

Jalankan dari root projek dengan Python 3.11+ (atau Python 3.9–3.10 dengan Cargo untuk membaca metadata crate). Operasi container memerlukan Docker Engine dan Compose v2. Rust, Node, rustfmt dan Clippy disediakan dalam imej development; tidak wajib dipasang di host. Generator menggunakan `rustfmt` host jika tersedia.

## Environment dan operasi

| Command | Fungsi |
| --- | --- |
| `./rustapp up` | Bina imej dan start mod biasa: DB, dua API dan NGINX |
| `./rustapp serve` | Bina imej dan start development dengan auto reload |
| `./rustapp down` | Stop environment aktif; kekalkan volume database dan cache |
| `./rustapp build` | Compile binary Rust debug dalam container |
| `./rustapp clean` | Bersihkan hasil compile Rust dalam volume development |
| `./rustapp check` | Semak compilation semua target |
| `./rustapp test` | Jalankan ujian Rust |
| `./rustapp fmt` | Format fail Rust pada host melalui container |
| `./rustapp clippy` | Analisis kod Rust |
| `./rustapp migrate` | Start DB jika perlu, jalankan migration dan keluar tanpa membuka server |
| `./rustapp logs` | Paparkan 100 baris log terakhir environment aktif |
| `./rustapp shell` | Buka Bash dalam container development yang sedang berjalan |

`up` dan `serve` menunggu health check berjaya dan membuka aplikasi di http://127.0.0.1:8080/items. Kedua-duanya menggunakan DB yang sama dan menggantikan container mod sebelumnya. Build pertama boleh mengambil masa; jika tempoh menunggu tamat, semak `./rustapp logs -f`.

```bash
./rustapp serve
./rustapp logs -f app --tail 50
./rustapp shell -- pwd
./rustapp build --release
./rustapp test validation --nocapture
./rustapp fmt --check
./rustapp clippy --strict
./rustapp migrate
./rustapp down
```

`up --no-build` dan `serve --no-build` menggunakan imej sedia ada. `logs` dan `down` mengenal pasti mod daripada container projek; `shell` memerlukan `serve` sedang berjalan. Kod dalam shell adalah read-only; sunting di host. `fmt` memasang kod sebagai writable dan menggunakan UID/GID host supaya pemilikan fail dikekalkan. `fmt --check` tidak mengubah fail. `clippy --strict` menganggap warning sebagai error.

Command Cargo menggunakan container sementara tanpa membuka port aplikasi dan berkongsi cache development. `build` hanya compile Rust; binary berada dalam volume `dev_target` pada `/app/target/debug/app` (atau `release/app`), bukan folder `target` host. Gunakan `up` untuk membina imej biasa termasuk aset web. `test` menjalankan ujian yang tidak ditanda ignored; ujian PostgreSQL yang ignored perlu dijalankan berasingan dengan DB ujian.

`migrate` menggunakan database projek yang sama, bukan DB ujian. Semak SQL sebelum menjalankannya; fail migration yang telah digunakan tidak boleh dipadam atau diubah. Tiada command reset database disediakan. `down` tidak memadam volume.

`clean` memadam kandungan hasil compile debug/release dalam volume `dev_target`, sambil mengekalkan direktori mount `/app/target`. Source code, database, cache dependency yang dimuat turun dan imej Docker dikekalkan. Build seterusnya akan compile semula. Untuk development, gunakan `./rustapp down`, `./rustapp clean`, kemudian `./rustapp serve` supaya watcher tidak membina semula ketika pembersihan berjalan.

## Menjana modul

```bash
./rustapp list
./rustapp module:list
./rustapp make:module suppliers --dry-run
./rustapp make:module suppliers --fields name:string,active:bool
./rustapp make:module products --api --fields name:string,qty:int
./rustapp make:module about --web
```

| Mod | Fail dan route yang dijana |
| --- | --- |
| Tanpa flag (web + API) | CRUD `/api/<nama>`, halaman senarai `/<nama>`, migration |
| `--api` | CRUD `/api/<nama>` dan migration |
| `--web` | Halaman `/<nama>` sahaja; tiada API, model atau migration |

`--web` dan `--api` tidak boleh digunakan serentak.

Mod API menghasilkan `controller.rs`, `model.rs`, `repository.rs`, `routes.rs`, `service.rs`, `validation.rs` dan `mod.rs`. Mod web menghasilkan `web.rs` dan `web/views/<nama>/index.html`. Mod `both` menggabungkan kedua-duanya.

CLI mendaftar modul dalam `src/modules/mod.rs`, API dalam `src/routes/api.rs`, dan web dalam `src/routes/web.rs`. NGINX memproksi semua route kepada Axum; tiada perubahan NGINX diperlukan apabila menambah modul. Generator menolak nama/fail sedia ada dan mengembalikan perubahan jika penulisan atau pemformatan gagal.

Halaman `both` ialah senarai baca sahaja menggunakan `/js/resource.js`; ia mengambil rekod daripada API dan memaparkan nilai sebagai teks. Bina borang mengikut domain modul jika perlu; contoh UI CRUD lengkap ada dalam modul inventori. Halaman `web` ialah HTML asas tanpa panggilan API. Untuk data yang dirender di server, tambah extractor `State<PgPool>` pada controller web dan gunakan service/repository yang sama.

## Medan dan migration

Nama modul/jadual/path menggunakan snake_case. Medan lalai ialah `name:string`; `id BIGINT` dijana automatik. Semua medan input wajib.

| Jenis | Rust | PostgreSQL |
| --- | --- | --- |
| string | String | VARCHAR(255), 1–255 aksara selepas trim |
| text | String | TEXT, tidak kosong selepas trim |
| int | i32 | INTEGER |
| bigint | i64 | BIGINT |
| bool | bool | BOOLEAN |

Tambah validasi domain dalam `validation.rs` dan `service.rs`. Untuk nilai BIGINT di luar julat integer selamat JavaScript, sesuaikan representasi JSON/UI sebelum menggunakannya dalam browser.

Migration bernombor seterusnya dicipta dalam `migrations/`. Gunakan `--no-migration` untuk jadual sedia ada yang sepadan. `--fields` dan `--no-migration` hanya diterima oleh mod `api`/`both`. Semak migration sebelum startup kerana SQLx menjalankannya secara automatik.

## Bina dan uji

```bash
./rustapp up
curl -i http://127.0.0.1:8080/suppliers
curl -i http://127.0.0.1:8080/api/suppliers -H 'Content-Type: application/json' -d '{"name":"Pembekal A","active":true}'
curl -i http://127.0.0.1:8080/api/suppliers
```

Gunakan ID daripada POST untuk GET, PUT dan DELETE di `/api/suppliers/{id}`. PUT memerlukan semua medan input. View dimasukkan dalam binary Rust; `./rustapp serve` mengurus compile dan browser reload selepas save. Dalam mod biasa, ulang `./rustapp up` selepas perubahan. Lihat README untuk menjalankan Axum tanpa NGINX.

```bash
./rustapp test
python3 tests/test_cli.py
python3 tests/test_commands.py
RUSTAPP_CHECK_GENERATED=1 python3 tests/test_cli.py
python3 tests/smoke.py
```

Ujian Python biasa menggunakan direktori sementara; `test_commands.py` menggunakan Docker palsu supaya semakan argumen/error tidak menghentikan container sebenar. Pilihan `RUSTAPP_CHECK_GENERATED=1` memerlukan Cargo di host.

## Nama crate

CLI membaca `[lib].name`, kemudian `[package].name` dengan sempang ditukar kepada garis bawah. Binary projek ini kekal `app` seperti `[[bin]]` dalam Cargo.toml dan Dockerfile.

```bash
./rustapp crate:name
./rustapp crate:sync --from vantara_kit --dry-run
./rustapp crate:sync --from vantara_kit
```

`crate:sync` hanya menggantikan import `use`, `pub use`, dan `pub(crate) use` yang bermula dengan nama crate lama dalam `src/` dan `tests/`. Semak `git diff`; macro, laluan di tengah kod dan dokumentasi perlu disemak sendiri.

`python3 scripts/module.py suppliers` ialah alias kepada `./rustapp make:module suppliers` dan kini turut menjana CRUD serta migration. Gunakan `--dry-run` untuk pratonton.

Modul auth default tersedia; lihat [AUTH.md](AUTH.md). Nama `auth`, `users`, `login`, `register`, `dashboard` dan jadual auth dikhaskan. Modul hasil generator masih public sehingga dipasang guard auth.
