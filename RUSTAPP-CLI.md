# Nama crate automatik

Setiap kali make:module dipanggil, CLI membaca [lib].name dahulu. Jika tiada, CLI menggunakan [package].name dengan sempang ditukar ke garis bawah. Contohnya nama pakej shtj-api menjadi shtj_api. Gunakan nama library Rust yang sah seperti hasil_core untuk [lib].name.

    ./rustapp crate:name
    ./rustapp crate:sync --from rustapp_kit --dry-run
    ./rustapp crate:sync --from rustapp_kit
    ./rustapp make:module suppliers

crate:sync hanya perlu untuk import lama. Ia mencari baris use, pub use dan pub(crate) use yang bermula dengan nama crate lama dalam fail Rust di src/ dan tests/. Semak git diff. Laluan dalam macro, penggunaan terus di tengah kod dan dokumentasi perlu disemak sendiri. Gunakan ./rustapp untuk modul baharu.

## Docker v3

Jika hanya menukar [lib].name, nama binary sedia ada kekal. Jika menukar [package].name, tambah blok berikut sekali dalam Cargo.toml supaya Dockerfile v3 masih menjumpai binary. Jika sudah ada [[bin]] untuk src/main.rs, kemas kini blok itu.

    [[bin]]
    name = "rustapp-kit"
    path = "src/main.rs"

Jalankan cargo check untuk menyelaraskan Cargo.lock selepas penukaran nama pakej. Kemudian jalankan cargo test --locked dan docker compose up -d --build. Jika tiada Cargo di host, jalankan arahan Cargo dalam container Rust yang memasang folder projek sebagai bind mount.

# Rustapp CLI untuk Rustapp DB

Ekstrak dua fail ke root projek yang mengandungi Cargo.toml. Jalankan pada Ubuntu dengan Python 3.11+ atau Python 3.9–3.10 dengan Cargo. rustfmt digunakan jika tersedia. Tiada perubahan kepada Cargo.toml atau Dockerfile. Jangan jalankan dalam container runtime.

    chmod +x rustapp
    ./rustapp list
    ./rustapp module:list
    ./rustapp make:module suppliers --dry-run
    ./rustapp make:module suppliers
    ./rustapp make:module products --fields name:string,qty:int,active:bool,price_sen:bigint,description:text

## Hasil

Setiap modul menerima tujuh fail dalam src/modules/<nama> untuk route, controller, model, validasi, service, repository dan mod.rs. Query menggunakan DB::table(). Generator mendaftar modul dalam src/modules/mod.rs dan menyambungkan router dalam src/routes/mod.rs. Ia menjana API sahaja. Tiada view atau JavaScript baharu.

Nama modul, jadual dan path sama. Gunakan snake_case. id BIGINT dijana automatik. Medan lalai ialah name:string. Semua medan wajib. Jenis string menerima 1–255 aksara, text menerima teks tanpa had 255, int ialah i32, bigint ialah i64 dan bool ialah boolean. Validasi teks membuang ruang awal dan akhir. Tambah peraturan domain dalam validation.rs dan service.rs.

Migration bernombor seterusnya dicipta dalam migrations/. Untuk jadual sedia ada yang sepadan, tambah --no-migration. Semak migration sebelum menjalankan aplikasi kerana SQLx menjalankannya semasa startup. Generator menolak folder modul sedia ada. Jika struktur router telah diubah banyak, semak keserasian dengan v3. Semak perubahan dengan git diff dan git status.

## Jalankan dan uji

    docker compose up -d --build
    curl -i http://127.0.0.1:8080/api/suppliers -H 'Content-Type: application/json' -d '{"name":"Pembekal A"}'
    curl -i http://127.0.0.1:8080/api/suppliers

Gunakan id daripada respons POST untuk GET, PUT dan DELETE di /api/suppliers/{id}. PUT perlu semua medan input. Jika NGINX masih menggunakan alamat container API lama, jalankan docker compose restart web. Jika port 8080 tidak diterbitkan, sesuaikan URL dengan konfigurasi tempatan.

API demo v3 tiada autentikasi. Setiap modul baharu terus tersedia kepada sesiapa yang boleh mencapai API selepas deploy. Semak kawalan akses sebelum menggunakan data sebenar.
