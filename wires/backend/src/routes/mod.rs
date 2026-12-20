pub mod auth;
pub mod connector;
pub mod harness;
pub mod node;
pub mod wire;

use actix_web::{HttpResponse, middleware::from_fn, web};
use sqlx::PgPool;

use crate::error::{ApiError, ApiResult};

pub type Db = web::Data<PgPool>;

async fn api_not_found() -> ApiResult<HttpResponse> {
    Err(ApiError::not_found("no such endpoint"))
}

pub fn api(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api")
            .wrap(from_fn(crate::auth::guard))
            .route("/login", web::post().to(auth::login))
            .route("/logout", web::post().to(auth::logout))
            .route("/me", web::get().to(auth::me))
            .route("/harnesses", web::get().to(harness::list))
            .route("/harnesses", web::post().to(harness::create))
            .route("/harnesses/import", web::post().to(harness::import))
            .route("/harnesses/{id}", web::get().to(harness::get))
            .route("/harnesses/{id}", web::patch().to(harness::patch))
            .route("/harnesses/{id}", web::delete().to(harness::delete))
            .route("/harnesses/{id}/duplicate", web::post().to(harness::duplicate))
            .route("/harnesses/{id}/full", web::get().to(harness::full))
            .route("/harnesses/{id}/revision", web::get().to(harness::revision))
            .route("/harnesses/{id}/export", web::get().to(harness::export))
            .route("/harnesses/{id}/wires.csv", web::get().to(harness::wires_csv))
            .route("/harnesses/{id}/nodes", web::post().to(node::create))
            .route("/harnesses/{id}/nodes/import", web::post().to(node::import))
            .route("/nodes/{id}", web::patch().to(node::patch))
            .route("/nodes/{id}", web::delete().to(node::delete))
            .route("/nodes/{id}/connectors", web::post().to(connector::create))
            .route("/connectors/{id}", web::patch().to(connector::patch))
            .route("/connectors/{id}", web::delete().to(connector::delete))
            .route("/pins/{id}", web::patch().to(connector::patch_pin))
            .route("/harnesses/{id}/wires", web::post().to(wire::create))
            .route("/wires/{id}", web::patch().to(wire::patch))
            .route("/wires/{id}", web::delete().to(wire::delete))
            .default_service(web::to(api_not_found)),
    );
}
