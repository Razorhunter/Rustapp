# Auth default Rustapp

Modul `src/modules/auth/` menyediakan borang web dan API JSON dengan sesi cookie. Jalankan `./rustapp serve`, kemudian buka **http://127.0.0.1:8080/register** untuk mencipta akaun. Tiada akaun atau kata laluan default.

| Halaman | Fungsi |
| --- | --- |
| `/login` | Log masuk dengan e-mel dan kata laluan |
| `/register` | Nama, e-mel, kata laluan dan pengesahan |
| `/forgot-password` | Hantar pautan reset melalui e-mel |
| `/reset-password#token=...` | Tetapkan kata laluan baharu daripada pautan e-mel |
| `/dashboard` | Halaman yang memerlukan login, dengan butang logout |

Selepas register/login, browser dibawa ke dashboard. Guest yang membuka dashboard dialihkan ke login. Demo inventori `/items` dan `/api/items` masih public; memasang modul auth tidak secara automatik melindungi semua modul. Email verification, remember-me, roles dan MFA belum disediakan.

## API Bearer (mobile, Postman, CLI)

Guna akaun yang sama dengan web, tanpa cookie atau header CSRF. Login berkongsi had percubaan dengan web.

    base=http://127.0.0.1:8080/api/auth/token
    curl -X POST "$base" -H 'Content-Type: application/json' -d '{"email":"user@example.com","password":"contoh-password"}'
    # Salin access_token daripada respons ke pemboleh ubah TOKEN
    curl "$base/me" -H "Authorization: Bearer $TOKEN"
    curl -i -X DELETE "$base" -H "Authorization: Bearer $TOKEN"

Login memulangkan 200 dengan `access_token`, `token_type` (Bearer), `expires_in` (43200 saat) dan `user`. Hanya hash token disimpan. Gunakan HTTPS di luar localhost. GET me memulangkan profil; DELETE membatalkan token semasa sahaja (204). Token tiada, salah, luput atau dibatalkan: 401. Reset kata laluan membatalkan semua token dan sesi pengguna.

Untuk melindungi handler API, tambah parameter `crate::modules::auth::ApiUser(user): crate::modules::auth::ApiUser` sebelum extractor body. Guard ini hanya menerima Bearer, bukan cookie.

## API sesi web

Semua POST memerlukan `Content-Type: application/json` dan `X-Requested-With: Rustapp`. API menggunakan cookie yang sama dengan web; simpan cookie dalam cookie jar untuk klien bukan browser. Permintaan browser cross-origin tidak dibenarkan.

| Kaedah dan endpoint | Input / hasil |
| --- | --- |
| `POST /api/auth/register` | `name`, `email`, `password`, `password_confirmation`; 201 + user + session cookie |
| `POST /api/auth/login` | `email`, `password`; 200 + user + session cookie |
| `GET /api/auth/me` | 200 `{id,name,email}` atau 401 |
| `POST /api/auth/logout` | `{}`; batalkan sesi semasa dan kosongkan cookie |
| `POST /api/auth/forgot-password` | `email`; mesej generik untuk akaun wujud/tidak wujud |
| `POST /api/auth/reset-password` | `token`, `password`, `password_confirmation`; tukar password dan batalkan semua sesi pengguna |

Nama wajib 1–100 aksara. E-mel dinormalisasi kepada lowercase dan unik. Kata laluan minimum 12 aksara, maksimum 128 bait, dengan pengesahan yang sepadan. Respons ralat auth berbentuk `{ "message": "..." }`, kecuali ralat extractor JSON/body Axum.

Contoh handler API yang memerlukan login:

```rust
use crate::modules::auth::{AuthUser, User};
use axum::Json;

async fn profile(AuthUser(user): AuthUser) -> Json<User> {
    Json(user)
}
```

Extractor ini memerlukan router berstate `PgPool`, seperti router sedia ada. Untuk endpoint mutasi baharu yang menggunakan cookie, turut gunakan perlindungan CSRF seperti modul auth; extractor sahaja hanya mengesahkan sesi. Hadkan query domain kepada `user.id` apabila data dimiliki pengguna.

## E-mel local dan SMTP

Compose menyediakan [Mailpit](https://mailpit.axllent.org/docs/install/docker/), peti masuk ujian di **http://127.0.0.1:8025**. Ia menangkap e-mel reset secara local, bukan menghantarnya ke peti masuk sebenar. SMTP tidak diterbitkan pada port host. Pautan reset hanya tersedia dalam e-mel, bukan respons API atau log aplikasi.

Tetapan local default dalam `.env.example`:

```dotenv
APP_URL=http://127.0.0.1:8080
MAIL_HOST=mailpit
MAIL_PORT=1025
MAIL_ENCRYPTION=none
MAIL_FROM_ADDRESS=noreply@rustapp.test
MAIL_USERNAME=
MAIL_PASSWORD=
```

Untuk server sebenar, gunakan `APP_URL=https://domain-anda` tanpa path, SMTP sebenar dengan `MAIL_ENCRYPTION=starttls` (biasanya 587) atau `tls` (biasanya 465), alamat penghantar sah dan credentials sendiri. TLS SMTP menggunakan pengesahan sijil. Mod `none` hanya diterima untuk host Mailpit/localhost. Cookie `Secure` diaktifkan apabila `APP_URL` menggunakan HTTPS. Semua instance mesti menggunakan konfigurasi APP_URL/SMTP yang sama. Selepas ubah `.env`, jalankan semula `./rustapp serve` atau `./rustapp up`.

## Penyimpanan dan lifecycle

Migration `003_auth.sql` menambah `users`, `auth_sessions`, `password_reset_tokens` dan `auth_rate_limits`; migration berjalan pada startup. Jangan ubah migration selepas ia digunakan.

- Kata laluan menggunakan [Argon2id melalui crate argon2](https://docs.rs/argon2/0.5.3/argon2/). Kerja hashing berjalan di blocking task supaya tidak menghalang runtime async.
- Sesi menggunakan token rawak 256-bit; DB menyimpan hash SHA-256 token, bukan token mentah. Cookie `HttpOnly`, `SameSite=Lax`, tempoh 12 jam. Login/register menggantikan sesi browser semasa.
- Reset menggunakan token rawak, disimpan sebagai hash; sah 30 minit dan sekali guna. Permintaan baharu menggantikan pautan lama. Password dan pembatalan sesi dikemas kini dalam transaksi.
- Token dalam fragment URL (`#token=...`) mengelakkan token masuk access log HTTP. JavaScript membersihkan fragment selepas membacanya; refresh halaman reset memerlukan buka semula pautan e-mel.
- Had cubaan dikongsi dalam DB: login 10 cubaan/e-mel/15 minit; forgot 3/e-mel/15 minit; had global 300 login dan 100 register/forgot/reset bagi setiap operasi/15 minit. Cubaan berjaya turut dikira. Nilai ini sesuai untuk starter tempatan; sesuaikan untuk skala deployment sebenar.
- Kegagalan SMTP direkod sebagai mesej generik dalam log dan token gagal dihantar dibatalkan. Periksa `./rustapp logs -f app` (atau `api1`/`api2` dalam mod biasa).

## Ujian

```bash
cargo test --locked
python3 tests/auth_smoke.py
```

Smoke test memerlukan stack development, akses Docker dan Mailpit local. Ia mencipta akaun ujian rawak, menguji pendaftaran, login, logout, CSRF, reset melalui SMTP, tamat tempoh, replay token, pembatalan sesi serta throttle, kemudian memadam akaun ujian. E-mel ujian kekal dalam Mailpit sehingga container dicipta semula. Ujian tidak menghantar e-mel luaran apabila konfigurasi local default digunakan.
