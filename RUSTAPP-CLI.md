# Rustapp CLI — Web + API

Jalankan dari root projek dengan Python 3.11+ (atau Python 3.9–3.10 dengan Cargo). `rustfmt` digunakan jika tersedia.

```bash
./rustapp list
./rustapp module:list
./rustapp make:module suppliers --dry-run
./rustapp make:module suppliers --fields name:string,active:bool
./rustapp make:module products --mode api --fields name:string,qty:int
./rustapp make:module about --mode web
```

| Mod | Fail dan route yang dijana |
| --- | --- |
| `both` (lalai) | CRUD `/api/<nama>`, halaman senarai `/<nama>`, migration |
| `api` | CRUD `/api/<nama>` dan migration |
| `web` | Halaman `/<nama>` sahaja; tiada API, model atau migration |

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
docker compose up -d --build
curl -i http://127.0.0.1:8080/suppliers
curl -i http://127.0.0.1:8080/api/suppliers -H 'Content-Type: application/json' -d '{"name":"Pembekal A","active":true}'
curl -i http://127.0.0.1:8080/api/suppliers
```

Gunakan ID daripada POST untuk GET, PUT dan DELETE di `/api/suppliers/{id}`. PUT memerlukan semua medan input. View dimasukkan dalam binary Rust; bina semula selepas perubahan HTML. Lihat README untuk menjalankan Axum tanpa NGINX.

```bash
cargo test --locked
python3 tests/test_cli.py
RUSTAPP_CHECK_GENERATED=1 python3 tests/test_cli.py
python3 tests/smoke.py
```

## Nama crate

CLI membaca `[lib].name`, kemudian `[package].name` dengan sempang ditukar kepada garis bawah. Binary projek ini kekal `app` seperti `[[bin]]` dalam Cargo.toml dan Dockerfile.

```bash
./rustapp crate:name
./rustapp crate:sync --from vantara_kit --dry-run
./rustapp crate:sync --from vantara_kit
```

`crate:sync` hanya menggantikan import `use`, `pub use`, dan `pub(crate) use` yang bermula dengan nama crate lama dalam `src/` dan `tests/`. Semak `git diff`; macro, laluan di tengah kod dan dokumentasi perlu disemak sendiri.

`python3 scripts/module.py suppliers` ialah alias kepada `./rustapp make:module suppliers` dan kini turut menjana CRUD serta migration. Gunakan `--dry-run` untuk pratonton.

Demo ini belum mempunyai autentikasi. Modul yang didaftarkan tersedia kepada semua pengguna yang boleh mencapai aplikasi.
