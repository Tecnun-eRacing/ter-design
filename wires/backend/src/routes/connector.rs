use actix_web::{HttpResponse, web};
use uuid::Uuid;

use super::Db;
use crate::db;
use crate::error::{ApiError, ApiResult, check_pin_count, clean_name, opt_text, patch_text};
use crate::models::{ConnectorRow, CreateConnector, PatchConnector, PatchPin, Pin};

pub async fn create(pool: Db, node_id: web::Path<Uuid>, body: web::Json<CreateConnector>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let name = clean_name(&body.name, "connector")?;
    check_pin_count(body.pin_count)?;
    if body.pin_labels.len() > body.pin_count as usize {
        return Err(ApiError::bad_request(format!(
            "{} pin labels given but pin_count is {}",
            body.pin_labels.len(),
            body.pin_count
        )));
    }
    let mut tx = pool.begin().await?;
    let (hid, is_open) = db::node_ctx(&mut tx, *node_id).await?;
    if is_open {
        return Err(ApiError::bad_request("connectors cannot be added to the OPEN node"));
    }
    db::lock_harness(&mut tx, hid).await?;
    db::ensure_connector_name_free(&mut tx, *node_id, &name, Uuid::nil()).await?;
    let sort_order = match body.sort_order {
        Some(s) => s,
        None => {
            let (s,): (i32,) =
                sqlx::query_as("SELECT COALESCE(MAX(sort_order) + 1, 0) FROM connector WHERE node_id = $1")
                    .bind(*node_id)
                    .fetch_one(&mut *tx)
                    .await?;
            s
        }
    };
    let row = ConnectorRow {
        id: Uuid::new_v4(),
        node_id: *node_id,
        name,
        part_number: opt_text(body.part_number),
        pin_count: body.pin_count,
        sort_order,
    };
    db::insert_connector(&mut tx, &row).await?;
    let mut labels = body.pin_labels.into_iter();
    for number in 1..=row.pin_count {
        let label = opt_text(labels.next().flatten());
        db::insert_pin(&mut tx, &Pin { id: Uuid::new_v4(), connector_id: row.id, number, label }).await?;
    }
    db::bump(&mut tx, hid).await?;
    let c = db::load_connector(&mut tx, row.id).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(c))
}

pub async fn patch(pool: Db, id: web::Path<Uuid>, body: web::Json<PatchConnector>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let name = body.name.as_deref().map(|n| clean_name(n, "connector")).transpose()?;
    if let Some(n) = body.pin_count {
        check_pin_count(n)?;
    }
    let mut tx = pool.begin().await?;
    let (hid, node_id, is_open) = db::connector_ctx(&mut tx, *id).await?;
    if is_open {
        return Err(ApiError::bad_request("the OPEN connector cannot be changed"));
    }
    db::lock_harness(&mut tx, hid).await?;
    if let Some(n) = &name {
        db::ensure_connector_name_free(&mut tx, node_id, n, *id).await?;
    }
    if let Some(new_count) = body.pin_count {
        let (old_count,): (i32,) = sqlx::query_as("SELECT pin_count FROM connector WHERE id = $1")
            .bind(*id)
            .fetch_one(&mut *tx)
            .await?;
        if new_count < old_count {
            let wired: Vec<(i32,)> = sqlx::query_as(
                "SELECT p.number FROM pin p WHERE p.connector_id = $1 AND p.number > $2 \
                 AND EXISTS (SELECT 1 FROM wire w WHERE w.from_pin = p.id OR w.to_pin = p.id) \
                 ORDER BY p.number",
            )
            .bind(*id)
            .bind(new_count)
            .fetch_all(&mut *tx)
            .await?;
            if !wired.is_empty() {
                let list: Vec<String> = wired.iter().map(|(n,)| n.to_string()).collect();
                return Err(ApiError::conflict(format!(
                    "cannot reduce pin count to {new_count}: pin{} {} still ha{} wires; delete or move them first",
                    if list.len() > 1 { "s" } else { "" },
                    list.join(", "),
                    if list.len() > 1 { "ve" } else { "s" },
                )));
            }
            sqlx::query("DELETE FROM pin WHERE connector_id = $1 AND number > $2")
                .bind(*id)
                .bind(new_count)
                .execute(&mut *tx)
                .await?;
        } else if new_count > old_count {
            for number in (old_count + 1)..=new_count {
                db::insert_pin(&mut tx, &Pin { id: Uuid::new_v4(), connector_id: *id, number, label: None }).await?;
            }
        }
    }
    sqlx::query(
        "UPDATE connector SET name = COALESCE($2, name), \
         part_number = CASE WHEN $3::text IS NULL THEN part_number WHEN $3 = '' THEN NULL ELSE $3 END, \
         pin_count = COALESCE($4, pin_count), sort_order = COALESCE($5, sort_order) WHERE id = $1",
    )
    .bind(*id)
    .bind(name)
    .bind(patch_text(body.part_number))
    .bind(body.pin_count)
    .bind(body.sort_order)
    .execute(&mut *tx)
    .await?;
    db::bump(&mut tx, hid).await?;
    let c = db::load_connector(&mut tx, *id).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(c))
}

pub async fn delete(pool: Db, id: web::Path<Uuid>) -> ApiResult<HttpResponse> {
    let mut tx = pool.begin().await?;
    let (hid, _, is_open) = db::connector_ctx(&mut tx, *id).await?;
    if is_open {
        return Err(ApiError::bad_request("the OPEN connector cannot be deleted"));
    }
    db::lock_harness(&mut tx, hid).await?;
    sqlx::query("DELETE FROM connector WHERE id = $1").bind(*id).execute(&mut *tx).await?;
    db::bump(&mut tx, hid).await?;
    tx.commit().await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn patch_pin(pool: Db, id: web::Path<Uuid>, body: web::Json<PatchPin>) -> ApiResult<HttpResponse> {
    let body = body.into_inner();
    let mut tx = pool.begin().await?;
    let (hid, is_open): (Uuid, bool) = sqlx::query_as(
        "SELECT n.harness_id, n.is_open FROM pin p JOIN connector c ON c.id = p.connector_id \
         JOIN node n ON n.id = c.node_id WHERE p.id = $1",
    )
    .bind(*id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("pin not found"))?;
    if is_open {
        return Err(ApiError::bad_request("the OPEN pin cannot be changed"));
    }
    db::lock_harness(&mut tx, hid).await?;
    let pin = sqlx::query_as::<_, Pin>(
        "UPDATE pin SET label = CASE WHEN $2::text IS NULL THEN label WHEN $2 = '' THEN NULL ELSE $2 END \
         WHERE id = $1 RETURNING *",
    )
    .bind(*id)
    .bind(patch_text(body.label))
    .fetch_one(&mut *tx)
    .await?;
    db::bump(&mut tx, hid).await?;
    tx.commit().await?;
    Ok(HttpResponse::Ok().json(pin))
}
