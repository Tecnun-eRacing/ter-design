//! Shared-password "auth": the cookie holds the password itself and is
//! compared on every request. Deliberately simple, as requested.

use actix_web::{
    Error, HttpRequest,
    body::MessageBody,
    dev::{ServiceRequest, ServiceResponse},
    http::Method,
    middleware::Next,
    web,
};

use crate::config::Config;
use crate::error::ApiError;
use crate::models::Role;

pub const COOKIE: &str = "wh_pw";

pub fn role_for_password(cfg: &Config, pw: &str) -> Option<Role> {
    if pw == cfg.edit_password {
        Some(Role::Edit)
    } else if pw == cfg.read_password {
        Some(Role::Read)
    } else {
        None
    }
}

pub fn role_of(req: &HttpRequest, cfg: &Config) -> Option<Role> {
    let c = req.cookie(COOKIE)?;
    role_for_password(cfg, c.value())
}

/// Middleware for the /api scope.
pub async fn guard(req: ServiceRequest, next: Next<impl MessageBody>) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let path = req.path();
    if path == "/api/login" || path == "/api/logout" {
        return next.call(req).await;
    }
    let cfg = req
        .app_data::<web::Data<Config>>()
        .ok_or_else(|| ApiError::internal("config missing"))?;
    let role = role_of(req.request(), cfg).ok_or_else(|| ApiError::unauthorized("not logged in"))?;
    let m = req.method();
    if m != Method::GET && m != Method::HEAD && role != Role::Edit {
        return Err(ApiError::forbidden("read-only access: editing needs the edit password").into());
    }
    next.call(req).await
}
