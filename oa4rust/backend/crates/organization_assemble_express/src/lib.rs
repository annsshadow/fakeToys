// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub mod endpoints;
pub mod endpoints_attr;
pub mod endpoints_duty2;
pub mod endpoints_group2;
pub mod endpoints_org;
pub mod endpoints_org2;
pub mod endpoints_person2;
pub mod endpoints_unit2;
pub const API_BASE: &str = "/organization_assemble_express";
pub mod routes;

/// 写面会话存在档：无会话先 401，在任何 `pool.get()` 之前（离线可证）。
pub(crate) fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_t7_org_sql_tests;
#[cfg(test)]
mod tests_u2;
#[cfg(test)]
mod tests_u2_closure;

pub fn organization_assemble_express_router(pool: Pool) -> axum::Router {
    routes::router(pool)
}

#[axum::debug_handler]
pub async fn get_express_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) as cnt FROM ORG_UNIT WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = row.get("cnt");

    let data = Value::Object(serde_json::Map::from_iter([
        ("enabled".to_string(), Value::Bool(count > 0)),
        (
            "syncInterval".to_string(),
            Value::Number(serde_json::Number::from(300i64)),
        ),
        (
            "maxRecords".to_string(),
            Value::Number(serde_json::Number::from(count)),
        ),
    ]));

    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
pub async fn list_organization_units(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, superior, level FROM ORG_UNIT WHERE deleted_at IS NULL ORDER BY level, name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert(
                "id".to_string(),
                Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
            );
            map.insert(
                "name".to_string(),
                Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
            );
            if let Some(v) = row.get::<_, Option<String>>("level") {
                if let Ok(n) = v.parse::<i32>() {
                    map.insert(
                        "type".to_string(),
                        Value::Number(serde_json::Number::from(n)),
                    );
                }
            }
            if let Some(v) = row.get::<_, Option<String>>("superior") {
                map.insert("parent".to_string(), Value::String(v));
            }
            Value::Object(map)
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
pub async fn sync_organization_data(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) as cnt FROM ORG_UNIT WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = row.get("cnt");

    let data = Value::Object(serde_json::Map::from_iter([
        ("synced".to_string(), Value::Bool(count > 0)),
        (
            "syncedRecords".to_string(),
            Value::Number(serde_json::Number::from(count)),
        ),
        ("lastSyncTime".to_string(), Value::String("".to_string())),
    ]));

    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
pub async fn get_express_status(
    _pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let data = Value::Object(serde_json::Map::from_iter([
        ("status".to_string(), Value::String("running".to_string())),
        ("lastSync".to_string(), Value::String("".to_string())),
        (
            "errors".to_string(),
            Value::Number(serde_json::Number::from(0i64)),
        ),
        (
            "warnings".to_string(),
            Value::Number(serde_json::Number::from(0i64)),
        ),
    ]));

    Ok(Json(ActionResult::success(data)))
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::organization_assemble_express_router(pool)
}
