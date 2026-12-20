use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub read_password: String,
    pub edit_password: String,
    pub bind: String,
    pub static_dir: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let get = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        Ok(Config {
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?,
            read_password: get("READ_PASSWORD", "hola"),
            edit_password: get("EDIT_PASSWORD", "holahola"),
            bind: get("BIND", "0.0.0.0:8080"),
            static_dir: get("STATIC_DIR", "./static"),
        })
    }
}
