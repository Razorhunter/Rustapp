use std::{env, net::SocketAddr};
pub struct Config {
    pub database_url: String,
    pub bind: SocketAddr,
    pub pool_size: u32,
}
impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let pool_size = env::var("POOL_SIZE")
            .unwrap_or_else(|_| "8".into())
            .parse()?;
        if pool_size == 0 {
            return Err("POOL_SIZE mesti positif".into());
        }
        Ok(Self {
            database_url: env::var("DATABASE_URL")?,
            bind: env::var("BIND_ADDR")
                .unwrap_or_else(|_| "0.0.0.0:8000".into())
                .parse()?,
            pool_size,
        })
    }
}
