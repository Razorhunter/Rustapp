mod config;
mod error;
mod modules;
mod routes;

use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let migrate_only = match args.as_slice() {
        [] => false,
        [command] if command == "migrate" => true,
        _ => return Err("Penggunaan: app [migrate]".into()),
    };
    let config = config::Config::load()?;
    let db = PgPoolOptions::new()
        .max_connections(config.pool_size)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!().run(&db).await?;
    if migrate_only {
        println!("Migration selesai.");
        return Ok(());
    }
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    axum::serve(listener, routes::router(db)).await?;
    Ok(())
}
