use actix_web::{HttpResponse, http::header, web};
use uuid::Uuid;

use super::Db;
use crate::db;
use crate::error::{ApiError, ApiResult, clean_name};
use crate::models::{CreateHarness, ExportHarness, Harness, PatchHarness, RevisionResp};
use crate::transfer;

pub async fn list(pool: Db) -> ApiResult<HttpResponse> {
    let rows = sqlx::query_as::<_, Harness>("SELECT * FROM harness ORDER BY updated_at DESC, name")
        .fetch_all(pool.get_ref())
        .await?;
    Ok(HttpResponse::Ok().json(rows))
}

pub async fn create(pool: Db, body: web::Json<CreateHarness>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let name = clean_name(&body.name, "harness")?;
    let mut tx = pool.begin().await?;
    let h = db::insert_harness(&mut tx, &name, body.description.trim()).await?;
    db::insert_node_tree(&mut tx, &db::open_node(h.id, db::OPEN_X, db::OPEN_Y)).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(h))
}

pub async fn get(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut conn = pool.acquire().await?;
    Ok(HttpResponse::Ok().json(db::get_harness(&mut conn, *id).await?))
}

pub async fn patch(pool: Db, id: web::Path<Uuid>, body: web::Json<PatchHarness>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let name = body.name.as_deref().map(|n| clean_name(n, "harness")).transpose()?;
    let description = body.description.map(|d| d.trim().to_string());
    let h = sqlx::query_as::<_, Harness>(
        "UPDATE harness SET name = COALESCE($2, name), description = COALESCE($3, description), \
         revision = revision + 1, updated_at = now() WHERE id = $1 RETURNING *",
    )
    .bind(*id)
    .bind(name)
    .bind(description)
    .fetch_optional(pool.get_ref())
    .await?
    .ok_or_else(|| ApiError::not_found("harness not found"))?;
    Ok(HttpResponse::Ok().json(h))
}

pub async fn delete(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let r = sqlx::query("DELETE FROM harness WHERE id = $1").bind(*id).execute(pool.get_ref()).await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::not_found("harness not found"));
    }
    Ok(HttpResponse::NoContent().finish())
}

async fn load_export(pool: &Db, id: Uuid) -> ApiResult<ExportHarness> {
    let mut conn = pool.acquire().await?;
    let h = db::get_harness(&mut conn, id).await?;
    let nodes = db::load_nodes(&mut conn, id).await?;
    let wires = db::load_wires(&mut conn, id).await?;
    Ok(transfer::build_export(&h, &nodes, &wires))
}

pub async fn duplicate(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut ex = load_export(&pool, *id).await?;
    let base: String = ex.name.chars().take(crate::error::MAX_NAME_LEN - 7).collect();
    ex.name = format!("{base} (copy)");
    let mut tx = pool.begin().await?;
    let h = transfer::import(&mut tx, &ex).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(h))
}

pub async fn import(pool: Db, body: web::Json<ExportHarness>) -> ApiResult<HttpResponse> {
    let mut tx = pool.begin().await?;
    let h = transfer::import(&mut tx, &body).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(h))
}

pub async fn full(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    // Repeatable-read snapshot so nodes and wires are consistent with each other.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *tx).await?;
    let full = db::load_full(&mut tx, *id).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(full))
}

pub async fn revision(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut conn = pool.acquire().await?;
    let h = db::get_harness(&mut conn, *id).await?;
    Ok(HttpResponse::Ok().json(RevisionResp { revision: h.revision }))
}

pub async fn export(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let ex = load_export(&pool, *id).await?;
    let body = serde_json::to_string_pretty(&ex).map_err(anyhow::Error::from)?;
    Ok(HttpResponse::Ok()
        .content_type("application/json")
        .insert_header((
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}.harness.json\"", transfer::safe_filename(&ex.name)),
        ))
        .body(body + "\n"))
}

pub async fn wires_csv(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut conn = pool.acquire().await?;
    let h = db::get_harness(&mut conn, *id).await?;
    let nodes = db::load_nodes(&mut conn, h.id).await?;
    let wires = db::load_wires(&mut conn, h.id).await?;
    Ok(HttpResponse::Ok()
        .content_type("text/csv; charset=utf-8")
        .insert_header((
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}.wires.csv\"", transfer::safe_filename(&h.name)),
        ))
        .body(transfer::build_csv(&nodes, &wires)))
}
