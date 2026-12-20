use actix_web::{HttpResponse, ResponseError, http::StatusCode};

use crate::models::ErrorBody;

/// API error rendered as `{"error": "..."}` with the given status.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub msg: String,
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(status: StatusCode, msg: impl Into<String>) -> Self {
        ApiError { status, msg: msg.into() }
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, msg)
    }
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, msg)
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, msg)
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, msg)
    }
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, msg)
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, msg)
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.status, self.msg)
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        self.status
    }
    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status).json(ErrorBody { error: self.msg.clone() })
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        match &e {
            sqlx::Error::RowNotFound => ApiError::not_found("not found"),
            sqlx::Error::Database(db) => match db.code().as_deref() {
                Some("23505") => ApiError::conflict(format!("already exists: {}", db.message())),
                Some("23503") => ApiError::bad_request(format!("invalid reference: {}", db.message())),
                Some("23514") => ApiError::bad_request(format!("invalid value: {}", db.message())),
                _ => {
                    log::error!("database error: {e}");
                    ApiError::internal("database error")
                }
            },
            _ => {
                log::error!("database error: {e}");
                ApiError::internal("database error")
            }
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        log::error!("internal error: {e:#}");
        ApiError::internal("internal error")
    }
}

// ---------- small input helpers ----------

pub const MAX_NAME_LEN: usize = 200;
pub const MAX_PINS: i32 = 1000;

/// Trimmed, non-empty name.
pub fn clean_name(s: &str, what: &str) -> ApiResult<String> {
    let t = s.trim();
    if t.is_empty() {
        return Err(ApiError::bad_request(format!("{what} name must not be empty")));
    }
    if t.chars().count() > MAX_NAME_LEN {
        return Err(ApiError::bad_request(format!(
            "{what} name is too long (max {MAX_NAME_LEN})"
        )));
    }
    Ok(t.to_string())
}

/// Optional text: trimmed, "" -> None.
pub fn opt_text(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Optional text for PATCH: None = unchanged, Some("") = clear, Some(x) = set (trimmed).
/// Passed to SQL as-is; the SQL uses `CASE WHEN $n IS NULL THEN col WHEN $n = '' THEN NULL ELSE $n END`.
pub fn patch_text(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string())
}

pub fn check_pin_count(n: i32) -> ApiResult<()> {
    if !(1..=MAX_PINS).contains(&n) {
        return Err(ApiError::bad_request(format!(
            "pin_count must be between 1 and {MAX_PINS}"
        )));
    }
    Ok(())
}
