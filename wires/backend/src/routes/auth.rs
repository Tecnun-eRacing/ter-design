use actix_web::{
    HttpRequest, HttpResponse,
    cookie::{Cookie, SameSite, time::Duration},
    web,
};

use crate::auth::{COOKIE, role_for_password, role_of};
use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::models::{LoginReq, MeResp};

fn cookie(value: String, max_age: Duration) -> Cookie<'static> {
    Cookie::build(COOKIE, value)
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(max_age)
        .finish()
}

pub async fn login(cfg: web::Data<Config>, body: web::Json<LoginReq>) -> ApiResult<HttpResponse> {
    let pw = body.into_inner().password;
    let role = role_for_password(&cfg, &pw).ok_or_else(|| ApiError::unauthorized("wrong password"))?;
    Ok(HttpResponse::Ok()
        .cookie(cookie(pw, Duration::days(30)))
        .json(MeResp { role }))
}

pub async fn logout() -> HttpResponse {
    HttpResponse::NoContent().cookie(cookie(String::new(), Duration::ZERO)).finish()
}

pub async fn me(req: HttpRequest, cfg: web::Data<Config>) -> ApiResult<HttpResponse> {
    let role = role_of(&req, &cfg).ok_or_else(|| ApiError::unauthorized("not logged in"))?;
    Ok(HttpResponse::Ok().json(MeResp { role }))
}
