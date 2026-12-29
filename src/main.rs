mod config;
mod error;
mod modules;
mod routes;

use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = config::Config::load()?;
    let db = PgPoolOptions::new()
        .max_connections(config.pool_size)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!().run(&db).await?;
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    axum::serve(listener, routes::router(db)).await?;
    Ok(())
}
