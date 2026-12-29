"""Create an unregistered, read-only starter module without touching existing code."""
from pathlib import Path
import sys
import re

root = Path(__file__).resolve().parents[1]
name = sys.argv[1] if len(sys.argv) == 2 else ''
keywords = set('as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while async await dyn abstract become box do final macro override priv typeof unsized virtual yield try gen health'.split())
if not re.fullmatch('[a-z][a-z0-9_]*', name) or name in keywords:
    sys.exit('Contoh penggunaan: python3 scripts/module.py suppliers')
module = root / 'src/modules' / name
view = root / 'web/views' / name
js = root / 'web/js' / (name + '.js')
if any(p.exists() for p in (module, view, js)):
    sys.exit('Nama telah digunakan. Tiada fail diubah.')
module.mkdir()
view.mkdir()
files = {
'mod.rs': 'mod controller;\nmod model;\nmod repository;\npub mod routes;\nmod service;\nmod validation;\n',
'routes.rs': '''use super::controller;
use axum::{Router, routing::get};
use sqlx::PgPool;

pub fn router() -> Router<PgPool> {
    Router::new().route("/MODULE", get(controller::list))
}
''',
'model.rs': '''#[derive(serde::Serialize, sqlx::FromRow)]
pub(super) struct Record {
    pub(super) id: i64,
    pub(super) name: String,
}
''',
'controller.rs': '''use super::{model::Record, service};
use crate::error::AppError;
use axum::{Json, extract::State};
use sqlx::PgPool;

pub(super) async fn list(State(db): State<PgPool>) -> Result<Json<Vec<Record>>, AppError> {
    Ok(Json(service::list(&db).await?))
}
''',
'service.rs': '''use super::{model::Record, repository};
use crate::error::AppError;
use sqlx::PgPool;

pub(super) async fn list(db: &PgPool) -> Result<Vec<Record>, AppError> {
    Ok(repository::list(db).await?)
}
''',
'repository.rs': '''use super::model::Record;
use sqlx::PgPool;

pub(super) async fn list(_db: &PgPool) -> Result<Vec<Record>, sqlx::Error> {
    // After migration replace the empty result with:
    // vantara_kit::database::DB::table("MODULE").select(["id", "name"]).get(_db).await
    Ok(Vec::new())
}
''',
'validation.rs': '// Add rules for create and update here.\n'
}
for filename, content in files.items():
    (module / filename).write_text(content.replace('MODULE', name))
(view / 'index.html').write_text('''<!doctype html>
<html lang="ms"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>MODULE</title><link rel="stylesheet" href="/style.css">
<script defer src="/js/MODULE.js"></script>
<main class="p-6"><h1 class="text-xl font-bold">MODULE</h1>
<p id="result">Memuatkan…</p></main></html>
'''.replace('MODULE', name))
js.write_text("""const output = document.querySelector('#result')
fetch('/api/MODULE').then(response => {
  if (!response.ok) throw new Error(response.status)
  return response.json()
}).then(rows => { output.textContent = rows.length + ' rekod' })
  .catch(() => { output.textContent = 'Gagal memuatkan rekod.' })
""".replace('MODULE', name))
print(f'''Daftar secara manual
src/modules/mod.rs       pub mod {name};
src/routes/mod.rs        .merge(crate::modules::{name}::routes::router()) sebelum ; terakhir pada let api
web/routes.conf          location = /{name} {{ try_files /views/{name}/index.html =404; }}
Jalankan docker compose up -d --build''')
