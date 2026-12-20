mod auth;
mod config;
mod db;
mod error;
mod models;
mod routes;
mod transfer;
mod validate;

use std::path::PathBuf;

use actix_files::{Files, NamedFile};
use actix_web::{
    App, HttpResponse, HttpServer,
    dev::{ServiceRequest, ServiceResponse, fn_service},
    middleware::Logger,
    web,
};
use anyhow::Context;
use sqlx::postgres::PgPoolOptions;

use crate::error::ApiError;

const MAX_JSON_BYTES: usize = 16 * 1024 * 1024;

async fn not_found() -> HttpResponse {
    HttpResponse::NotFound().json(models::ErrorBody { error: "not found".into() })
}

#[actix_web::main]
async fn main() -> anyhow::Result<()> {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));
    let cfg = config::Config::from_env()?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&cfg.database_url)
        .await
        .context("connecting to the database")?;
    sqlx::migrate!("./migrations").run(&pool).await.context("running migrations")?;
    log::info!("migrations applied");

    let static_dir = PathBuf::from(&cfg.static_dir);
    let index = static_dir.join("index.html");
    let serve_static = static_dir.is_dir();
    if !serve_static {
        log::warn!("static dir {} not found; serving the API only", static_dir.display());
    } else if !index.is_file() {
        log::warn!("{} not found; SPA fallback will 404", index.display());
    }

    let bind = cfg.bind.clone();
    log::info!("listening on {bind}");
    let cfg_data = web::Data::new(cfg);
    let pool_data = web::Data::new(pool);

    HttpServer::new(move || {
        let json_cfg = web::JsonConfig::default()
            .limit(MAX_JSON_BYTES)
            .error_handler(|err, _| ApiError::bad_request(format!("invalid JSON body: {err}")).into());
        let path_cfg =
            web::PathConfig::default().error_handler(|err, _| ApiError::bad_request(format!("invalid path: {err}")).into());

        let mut app = App::new()
            .wrap(Logger::default())
            .app_data(cfg_data.clone())
            .app_data(pool_data.clone())
            .app_data(json_cfg)
            .app_data(path_cfg)
            .configure(routes::api);

        if serve_static {
            let index = index.clone();
            app = app.service(
                Files::new("/", &static_dir)
                    .index_file("index.html")
                    .default_handler(fn_service(move |req: ServiceRequest| {
                        let index = index.clone();
                        async move {
                            let (req, _) = req.into_parts();
                            let res = match NamedFile::open(&index) {
                                Ok(f) => f.into_response(&req),
                                Err(_) => not_found().await,
                            };
                            Ok(ServiceResponse::new(req, res))
                        }
                    })),
            );
        }
        app.default_service(web::to(not_found))
    })
    .bind(&bind)
    .with_context(|| format!("binding {bind}"))?
    .run()
    .await?;
    Ok(())
}
