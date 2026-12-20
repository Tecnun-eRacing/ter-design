use actix_web::{HttpResponse, web};
use sqlx::PgConnection;
use uuid::Uuid;

use super::Db;
use crate::db;
use crate::error::{ApiError, ApiResult, opt_text, patch_text};
use crate::models::{CreateWire, PatchWire, Wire};

async fn check_pin_in(conn: &mut PgConnection, pin: Uuid, hid: Uuid, which: &str) -> ApiResult<()> {
    match db::pin_harness(conn, pin).await? {
        Some(h) if h == hid => Ok(()),
        Some(_) => Err(ApiError::bad_request(format!("{which} pin belongs to another harness"))),
        None => Err(ApiError::bad_request(format!("{which} pin does not exist"))),
    }
}

pub async fn create(pool: Db, hid: web::Path<Uuid>, body: web::Json<CreateWire>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let hid = *hid;
    let mut tx = pool.begin().await?;
    db::lock_harness(&mut tx, hid).await?;
    check_pin_in(&mut tx, body.from_pin, hid, "from").await?;
    let to_pin = match body.to_pin {
        Some(p) => {
            check_pin_in(&mut tx, p, hid, "to").await?;
            p
        }
        None => db::open_pin(&mut tx, hid).await?,
    };
    if body.from_pin == to_pin {
        return Err(ApiError::bad_request("a wire cannot connect a pin to itself"));
    }
    let w = Wire {
        id: Uuid::new_v4(),
        harness_id: hid,
        from_pin: body.from_pin,
        to_pin,
        color: opt_text(body.color),
        gauge: opt_text(body.gauge),
        label: opt_text(body.label),
        multiwire: body.multiwire,
        notes: opt_text(body.notes),
    };
    db::insert_wire(&mut tx, &w).await?;
    db::bump(&mut tx, hid).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(w))
}

pub async fn patch(pool: Db, id: web::Path<Uuid>, body: web::Json<PatchWire>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let mut tx = pool.begin().await?;
    let cur = sqlx::query_as::<_, Wire>("SELECT * FROM wire WHERE id = $1")
        .bind(*id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::not_found("wire not found"))?;
    let hid = cur.harness_id;
    db::lock_harness(&mut tx, hid).await?;
    if let Some(p) = body.from_pin {
        check_pin_in(&mut tx, p, hid, "from").await?;
    }
    if let Some(p) = body.to_pin {
        check_pin_in(&mut tx, p, hid, "to").await?;
    }
    if body.from_pin.unwrap_or(cur.from_pin) == body.to_pin.unwrap_or(cur.to_pin) {
        return Err(ApiError::bad_request("a wire cannot connect a pin to itself"));
    }
    let w = sqlx::query_as::<_, Wire>(
        "UPDATE wire SET from_pin = COALESCE($2, from_pin), to_pin = COALESCE($3, to_pin), \
         color = CASE WHEN $4::text IS NULL THEN color WHEN $4 = '' THEN NULL ELSE $4 END, \
         gauge = CASE WHEN $5::text IS NULL THEN gauge WHEN $5 = '' THEN NULL ELSE $5 END, \
         label = CASE WHEN $6::text IS NULL THEN label WHEN $6 = '' THEN NULL ELSE $6 END, \
         multiwire = COALESCE($7, multiwire), \
         notes = CASE WHEN $8::text IS NULL THEN notes WHEN $8 = '' THEN NULL ELSE $8 END \
         WHERE id = $1 RETURNING *",
    )
    .bind(*id)
    .bind(body.from_pin)
    .bind(body.to_pin)
    .bind(patch_text(body.color))
    .bind(patch_text(body.gauge))
    .bind(patch_text(body.label))
    .bind(body.multiwire)
    .bind(patch_text(body.notes))
    .fetch_one(&mut *tx)
    .await?;
    db::bump(&mut tx, hid).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(w))
}

pub async fn delete(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut tx = pool.begin().await?;
    let (hid,): (Uuid,) = sqlx::query_as("DELETE FROM wire WHERE id = $1 RETURNING harness_id")
        .bind(*id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::not_found("wire not found"))?;
    db::bump(&mut tx, hid).await?;
    tx.commit().await?;
    Ok(HttpResponse::NoContent().finish())
}
