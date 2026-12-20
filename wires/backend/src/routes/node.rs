use actix_web::{HttpResponse, web};
use uuid::Uuid;

use super::Db;
use crate::db;
use crate::error::{ApiError, ApiResult, clean_name, opt_text, patch_text};
use crate::models::{CreateNode, ImportNodes, NodeRow, PatchNode};
use crate::transfer;

fn check_coord(v: f64) -> ApiResult<f64> {
    if v.is_finite() { Ok(v) } else { Err(ApiError::bad_request("x/y must be finite numbers")) }
}

pub async fn create(pool: Db, hid: web::Path<Uuid>, body: web::Json<CreateNode>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let name = clean_name(&body.name, "node")?;
    let row = NodeRow {
        id: Uuid::new_v4(),
        harness_id: *hid,
        name,
        description: body.description.trim().to_string(),
        x: check_coord(body.x)?,
        y: check_coord(body.y)?,
        color: opt_text(body.color),
        is_open: false,
        is_through: false,
    };
    let mut tx = pool.begin().await?;
    db::lock_harness(&mut tx, row.harness_id).await?;
    db::ensure_node_name_free(&mut tx, row.harness_id, &row.name, row.id).await?;
    db::insert_node(&mut tx, &row).await?;
    db::bump(&mut tx, row.harness_id).await?;
    let node = db::load_node(&mut tx, row.id).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(node))
}

pub async fn patch(pool: Db, id: web::Path<Uuid>, body: web::Json<PatchNode>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let mut tx = pool.begin().await?;
    let (hid, is_open) = db::node_ctx(&mut tx, *id).await?;
    if is_open && (body.name.is_some() || body.description.is_some() || body.color.is_some() || body.is_through.is_some())
    {
        return Err(ApiError::bad_request("the OPEN node can only be moved (x/y)"));
    }
    let name = body.name.as_deref().map(|n| clean_name(n, "node")).transpose()?;
    let x = body.x.map(check_coord).transpose()?;
    let y = body.y.map(check_coord).transpose()?;
    db::lock_harness(&mut tx, hid).await?;
    if let Some(n) = &name {
        db::ensure_node_name_free(&mut tx, hid, n, *id).await?;
    }
    sqlx::query(
        "UPDATE node SET name = COALESCE($2, name), description = COALESCE($3, description), \
         x = COALESCE($4, x), y = COALESCE($5, y), \
         color = CASE WHEN $6::text IS NULL THEN color WHEN $6 = '' THEN NULL ELSE $6 END, \
         is_through = COALESCE($7, is_through) \
         WHERE id = $1",
    )
    .bind(*id)
    .bind(name)
    .bind(body.description.map(|d| d.trim().to_string()))
    .bind(x)
    .bind(y)
    .bind(patch_text(body.color))
    .bind(body.is_through)
    .execute(&mut *tx)
    .await?;
    db::bump(&mut tx, hid).await?;
    let node = db::load_node(&mut tx, *id).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(node))
}

/// Add nodes (with connectors and pins, no wires) from JSON: node import and copy/paste.
pub async fn import(pool: Db, hid: web::Path<Uuid>, body: web::Json<ImportNodes>) -> ApiResult<HttpResponse> {
    let mut tx = pool.begin().await?;
    let nodes = transfer::import_nodes(&mut tx, *hid, &body).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(nodes))
}

pub async fn delete(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut tx = pool.begin().await?;
    let (hid, is_open) = db::node_ctx(&mut tx, *id).await?;
    if is_open {
        return Err(ApiError::bad_request("the OPEN node cannot be deleted"));
    }
    db::lock_harness(&mut tx, hid).await?;
    sqlx::query("DELETE FROM node WHERE id = $1").bind(*id).execute(&mut *tx).await?;
    db::bump(&mut tx, hid).await?;
    tx.commit().await?;
    Ok(HttpResponse::NoContent().finish())
}
